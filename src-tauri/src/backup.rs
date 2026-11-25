use rusqlite::{params, Connection, OpenFlags};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Visible folder (inside Documents) where snapshots are kept.
pub const FOLDER_NAME: &str = "Photo Coverage Backups";
/// Number of snapshots kept before the oldest are deleted.
pub const RETAIN: usize = 14;
/// How stale the newest snapshot may be before a launch takes another.
const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const PREFIX: &str = "checklist-";
const SUFFIX: &str = ".db";

pub struct FileEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// Writes a consistent copy of the live database into `dir`, then enforces
/// retention. Uses `VACUUM INTO` because a plain file copy would miss data
/// still sitting in the WAL.
pub fn write_snapshot(conn: &Connection, dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|error| {
        format!(
            "Could not create the backup folder at {}: {error}",
            dir.display()
        )
    })?;

    let stamp: String = conn
        .query_row(
            "SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Could not read the clock for the backup: {error}"))?;

    let path = unique_path(dir, &stamp);
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy().as_ref()])
        .map_err(|error| format!("Could not write the backup: {error}"))?;
    strip_biometrics(&path)?;

    prune(dir, RETAIN);
    Ok(path)
}

/// A backup never carries children's face vectors. Boxes, provenance, consent
/// flags and job cursors stay; embeddings, gallery rows and enrolment faces go.
/// Restore marks everything for analysis, which rebuilds the gallery.
fn strip_biometrics(path: &Path) -> Result<(), String> {
    let conn = Connection::open(path)
        .map_err(|error| format!("Could not open the new backup: {error}"))?;
    let has_faces: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'faces')",
            [],
            |row| row.get(0),
        )
        .unwrap_or(false);
    if !has_faces {
        // A pre-migration snapshot from before this feature has no vectors.
        return Ok(());
    }
    conn.execute_batch(
        "PRAGMA foreign_keys = OFF;
         UPDATE faces SET embedding = NULL, matched_student_id = NULL;
         DELETE FROM face_references;
         DELETE FROM faces WHERE photo_id IS NULL;
         PRAGMA foreign_keys = ON;",
    )
    .map_err(|error| format!("Could not remove face vectors from the backup: {error}"))?;
    Ok(())
}

/// Writes a snapshot from its own connection, so a background thread can back
/// up without taking the connection the UI holds.
pub fn snapshot_file(db_path: &Path, dir: &Path) -> Result<PathBuf, String> {
    let conn = Connection::open(db_path)
        .map_err(|error| format!("Could not open the database for the backup: {error}"))?;
    let _ = conn.busy_timeout(Duration::from_secs(5));
    write_snapshot(&conn, dir)
}

/// True when the newest snapshot is missing or at least a day old.
pub fn is_due(dir: &Path) -> bool {
    match list(dir).into_iter().next() {
        None => true,
        Some(entry) => entry
            .modified
            .and_then(|modified| modified.elapsed().ok())
            .map(|age| age >= MAX_AGE)
            .unwrap_or(true),
    }
}

/// Snapshots newest first. Files that are empty or do not carry a SQLite
/// header are left out: an interrupted write leaves those behind, and they are
/// neither usable snapshots nor evidence that today's backup exists.
pub fn list(dir: &Path) -> Vec<FileEntry> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut backups: Vec<FileEntry> = entries
        .flatten()
        .filter_map(|entry| {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !is_backup_name(&file_name) {
                return None;
            }
            let path = entry.path();
            if !is_snapshot(&path) {
                return None;
            }
            let metadata = entry.metadata().ok()?;
            Some(FileEntry {
                path,
                file_name,
                size: metadata.len(),
                modified: metadata.modified().ok(),
            })
        })
        .collect();

    backups.sort_by(|left, right| right.file_name.cmp(&left.file_name));
    backups
}

/// Replaces the contents of `conn` with the snapshot at `source`, leaving the
/// connection usable. The backup is opened read-only, and SQLite's backup API
/// copies page by page so a partially written restore is not left behind.
pub fn restore_into(source: &Path, conn: &mut Connection) -> Result<(), String> {
    if !is_snapshot(source) {
        return Err("That backup is empty or damaged.".to_string());
    }
    let from = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Could not open that backup: {error}"))?;
    let restore = rusqlite::backup::Backup::new(&from, conn)
        .map_err(|error| format!("Could not start the restore: {error}"))?;
    restore
        .run_to_completion(128, Duration::from_millis(5), None)
        .map_err(|error| format!("Could not restore that backup: {error}"))
}

fn prune(dir: &Path, keep: usize) {
    let mut backups = list(dir);
    if backups.len() <= keep {
        return;
    }
    for entry in backups.split_off(keep) {
        let _ = fs::remove_file(entry.path);
    }
}

fn unique_path(dir: &Path, stamp: &str) -> PathBuf {
    let mut path = dir.join(format!("{PREFIX}{stamp}{SUFFIX}"));
    let mut suffix = 2;
    while path.exists() {
        path = dir.join(format!("{PREFIX}{stamp}-{suffix}{SUFFIX}"));
        suffix += 1;
    }
    path
}

fn is_backup_name(name: &str) -> bool {
    name.starts_with(PREFIX) && name.ends_with(SUFFIX)
}

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

/// True when the file starts with SQLite's header, which a zero-length file
/// left behind by an interrupted `VACUUM INTO` does not.
fn is_snapshot(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    file.read_exact(&mut header).is_ok() && &header == SQLITE_MAGIC
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "checklist-backup-{}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seeded_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO students (name) VALUES ('Ada')", [])
            .unwrap();
        conn
    }

    #[test]
    fn snapshot_can_be_opened_and_contains_the_data() {
        let root = scratch_dir("snapshot");
        let dir = root.join("backups");
        let conn = seeded_db();

        let path = write_snapshot(&conn, &dir).unwrap();

        let copy = Connection::open(&path).unwrap();
        let students: i64 = copy
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(students, 1);
        assert!(path.file_name().unwrap().to_string_lossy().ends_with(".db"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn snapshots_carry_boxes_but_never_face_vectors() {
        let root = scratch_dir("vectors");
        let dir = root.join("backups");
        let conn = seeded_db();
        conn.execute(
            "INSERT INTO activities (name, date) VALUES ('Trip', '2026-09-01')",
            [],
        )
        .unwrap();
        let activity = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, '/tmp/a.jpg')",
            params![activity],
        )
        .unwrap();
        let photo = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO faces (photo_id, box_x, box_y, box_w, box_h, score, embedding, model)
             VALUES (?1, 0.1, 0.1, 0.2, 0.2, 0.9, ?2, 'm')",
            params![photo, crate::db::embedding_bytes(&[1.0, 0.0])],
        )
        .unwrap();
        let face = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO face_references (student_id, face_id) VALUES (1, ?1)",
            params![face],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO faces (student_id, box_x, box_y, box_w, box_h, score, embedding, model)
             VALUES (1, 0.1, 0.1, 0.2, 0.2, 0.9, ?1, 'm')",
            params![crate::db::embedding_bytes(&[0.0, 1.0])],
        )
        .unwrap();

        let path = write_snapshot(&conn, &dir).unwrap();

        let copy = Connection::open(&path).unwrap();
        let vectors: i64 = copy
            .query_row(
                "SELECT COUNT(*) FROM faces WHERE embedding IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let references: i64 = copy
            .query_row("SELECT COUNT(*) FROM face_references", [], |row| row.get(0))
            .unwrap();
        let boxes: i64 = copy
            .query_row("SELECT COUNT(*) FROM faces", [], |row| row.get(0))
            .unwrap();
        assert_eq!(vectors, 0);
        assert_eq!(references, 0);
        assert_eq!(boxes, 1);

        fs::remove_dir_all(&root).unwrap();
    }

    /// A file that passes the header check, enough for list/prune/is_due.
    fn touch_snapshot(path: &Path) {
        fs::write(path, b"SQLite format 3\0placeholder").unwrap();
    }

    #[test]
    fn retention_keeps_the_newest_snapshots() {
        let root = scratch_dir("retention");
        for day in 1..=16 {
            touch_snapshot(&root.join(format!("checklist-2026-01-{day:02}-120000.db")));
        }

        prune(&root, 14);

        let remaining = list(&root);
        assert_eq!(remaining.len(), 14);
        assert_eq!(remaining[0].file_name, "checklist-2026-01-16-120000.db");
        assert!(!root.join("checklist-2026-01-01-120000.db").exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_fresh_snapshot_is_not_due() {
        let root = scratch_dir("due");
        assert!(is_due(&root));

        touch_snapshot(&root.join("checklist-2026-01-01-120000.db"));
        assert!(!is_due(&root));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn empty_and_damaged_files_do_not_count_as_snapshots() {
        let root = scratch_dir("junk");
        let dir = root.join("backups");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("checklist-2026-01-03-120000.db"), b"").unwrap();
        fs::write(dir.join("checklist-2026-01-02-120000.db"), b"not a database").unwrap();

        assert!(list(&dir).is_empty());
        assert!(is_due(&dir));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn restoring_a_damaged_backup_is_refused() {
        let root = scratch_dir("damaged");
        let path = root.join("checklist-2026-01-03-120000.db");
        fs::write(&path, b"").unwrap();

        let mut live = seeded_db();
        let error = restore_into(&path, &mut live).unwrap_err();
        assert!(error.contains("empty or damaged"));

        let students: i64 = live
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(students, 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn restoring_replaces_the_live_data() {
        let root = scratch_dir("restore");
        let source_path = root.join("source.db");
        let source = Connection::open(&source_path).unwrap();
        crate::db::migrate(&source).unwrap();
        source
            .execute("INSERT INTO students (name) VALUES ('Ada')", [])
            .unwrap();
        drop(source);

        let mut live = Connection::open_in_memory().unwrap();
        crate::db::migrate(&live).unwrap();
        live.execute("INSERT INTO students (name) VALUES ('Other')", [])
            .unwrap();

        restore_into(&source_path, &mut live).unwrap();

        let names: Vec<String> = live
            .prepare("SELECT name FROM students ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(names, vec!["Ada".to_string()]);

        fs::remove_dir_all(&root).unwrap();
    }
}
