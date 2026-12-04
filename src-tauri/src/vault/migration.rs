use crate::vault::intake::{
    copy_and_verify_allow_symlinks, hash_file_blake3_allow_symlinks, sanitize_filename,
};
use crate::vault::media::{copy_managed_media, remove_managed_media, MediaKind};
use crate::vault::{
    ensure_vault_dirs, is_sqlite_file, validate_new_vault_location, write_config, OpenedVault,
    ASSETS_DIR_NAME, VAULT_DB_NAME,
};
use crate::{backup, db};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const MIGRATION_PROGRESS_EVENT: &str = "vault-migration-progress";
const MIGRATION_IN_PROGRESS_KEY: &str = "vault_migration_in_progress";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MigratedAssetKind {
    Photo,
    StudentPicture,
    ActivityCover,
    EnrolmentFace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingMigrationFile {
    pub kind: MigratedAssetKind,
    pub file_name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationProgress {
    pub completed: usize,
    pub total: usize,
    pub migrated: usize,
    pub missing: usize,
    pub current_file: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub vault_path: String,
    pub safety_backup_path: Option<String>,
    pub photos_migrated: usize,
    pub student_pictures_migrated: usize,
    pub activity_covers_migrated: usize,
    pub enrolment_faces_migrated: usize,
    pub hashes_backfilled: usize,
    pub missing_files: Vec<MissingMigrationFile>,
}

pub fn is_legacy_external_path(stored: &str) -> bool {
    let trimmed = stored.trim();
    !trimmed.is_empty() && Path::new(trimmed).is_absolute()
}

pub fn is_migration_in_progress(conn: &Connection) -> Result<bool, String> {
    let val = db::get_setting(conn, MIGRATION_IN_PROGRESS_KEY)
        .map_err(|error| format!("Could not read migration state: {error}"))?;
    Ok(val.as_deref() == Some("1"))
}

pub fn set_migration_in_progress(conn: &Connection, in_progress: bool) -> Result<(), String> {
    if in_progress {
        db::set_setting(conn, MIGRATION_IN_PROGRESS_KEY, "1")
            .map_err(|error| format!("Could not record migration state: {error}"))
    } else {
        conn.execute(
            "DELETE FROM settings WHERE key = ?1",
            params![MIGRATION_IN_PROGRESS_KEY],
        )
        .map_err(|error| format!("Could not clear migration state: {error}"))?;
        Ok(())
    }
}

pub fn count_remaining_legacy_paths(conn: &Connection) -> Result<usize, String> {
    let mut count = 0usize;
    count += query_legacy_rows(conn, "SELECT id, path FROM photos ORDER BY id")?.len();
    count += query_legacy_rows(
        conn,
        "SELECT id, picture_path FROM students WHERE picture_path IS NOT NULL ORDER BY id",
    )?
    .len();
    count += query_legacy_rows(
        conn,
        "SELECT id, picture_path FROM activities WHERE picture_path IS NOT NULL ORDER BY id",
    )?
    .len();
    count += query_legacy_rows(
        conn,
        "SELECT id, source_path FROM faces WHERE source_path IS NOT NULL ORDER BY id",
    )?
    .len();
    Ok(count)
}

/// If the Vault's database has an interrupted migration marker, returns
/// `Ok(Some(remaining_count))`. Otherwise returns `Ok(None)`.
pub fn pending_migration_count_if_in_progress(conn: &Connection) -> Result<Option<usize>, String> {
    if !is_migration_in_progress(conn)? {
        return Ok(None);
    }
    let remaining = count_remaining_legacy_paths(conn)?;
    Ok(Some(remaining))
}

/// Inspects a configured Vault folder on disk to check whether a previous
/// migration was interrupted partway through.
pub fn check_incomplete_migration(vault_dir: &Path) -> Result<Option<usize>, String> {
    let db_path = vault_dir.join(VAULT_DB_NAME);
    if !db_path.is_file() || !is_sqlite_file(&db_path) {
        return Ok(None);
    }
    let conn = db::connect(&db_path)
        .map_err(|error| format!("Could not inspect Vault migration state: {error}"))?;
    pending_migration_count_if_in_progress(&conn)
}

/// Copies the legacy Application Support database into `<vault_dir>/vault.db`
/// without modifying or deleting the legacy database, writes a pre-migration
/// safety copy into `pre_migration_dir`, upgrades the copied database to the
/// current schema, marks migration as in progress, and persists the Vault pointer.
pub fn initialize_migrated_vault(
    app_data_dir: &Path,
    legacy_db_path: &Path,
    vault_dir: &Path,
    pre_migration_dir: &Path,
) -> Result<(OpenedVault, PathBuf), String> {
    if !legacy_db_path.is_file() || !is_sqlite_file(legacy_db_path) {
        return Err("Could not find a valid legacy database to migrate.".to_string());
    }
    validate_new_vault_location(app_data_dir, vault_dir)?;
    let vault_db_path = vault_dir.join(VAULT_DB_NAME);
    if vault_db_path.exists() {
        return Err(
            "That folder already contains a Vault. Choose an empty folder for migration or open the existing Vault instead."
                .to_string(),
        );
    }

    fs::create_dir_all(vault_dir)
        .map_err(|error| format!("Could not create the Vault folder: {error}"))?;
    ensure_vault_dirs(vault_dir)?;

    let cleanup_copied_db = || {
        let _ = fs::remove_file(&vault_db_path);
        let _ = fs::remove_file(sidecar_path(&vault_db_path, "-wal"));
        let _ = fs::remove_file(sidecar_path(&vault_db_path, "-shm"));
    };

    // Copy the legacy DB (and any WAL/SHM sidecars if present) read-only so the
    // legacy Application Support database is never opened or modified in place.
    if let Err(error) = copy_and_verify_allow_symlinks(legacy_db_path, &vault_db_path) {
        cleanup_copied_db();
        return Err(format!("Could not copy the legacy database: {error}"));
    }
    for suffix in ["-wal", "-shm"] {
        let legacy_sidecar = sidecar_path(legacy_db_path, suffix);
        if legacy_sidecar.is_file() {
            let dst_sidecar = sidecar_path(&vault_db_path, suffix);
            if let Err(error) = copy_and_verify_allow_symlinks(&legacy_sidecar, &dst_sidecar) {
                cleanup_copied_db();
                return Err(format!("Could not copy the legacy database sidecar: {error}"));
            }
        }
    }

    let conn = match db::connect(&vault_db_path) {
        Ok(conn) => conn,
        Err(error) => {
            cleanup_copied_db();
            return Err(format!("Could not open the copied Vault database: {error}"));
        }
    };

    let safety_backup_path = match backup::write_snapshot(&conn, pre_migration_dir) {
        Ok(path) => path,
        Err(error) => {
            drop(conn);
            cleanup_copied_db();
            return Err(format!("Could not create pre-migration safety copy: {error}"));
        }
    };

    if let Err(error) = db::migrate(&conn) {
        drop(conn);
        cleanup_copied_db();
        return Err(format!("Could not upgrade the copied Vault database: {error}"));
    }

    if let Err(error) = set_migration_in_progress(&conn, true) {
        drop(conn);
        cleanup_copied_db();
        return Err(error);
    }

    if let Err(error) = write_config(app_data_dir, vault_dir) {
        drop(conn);
        cleanup_copied_db();
        return Err(error);
    }

    Ok((
        OpenedVault {
            root: vault_dir.to_path_buf(),
            db_path: vault_db_path,
            conn,
        },
        safety_backup_path,
    ))
}

/// Migrates all remaining legacy external image paths across activity photos,
/// student pictures, activity covers, and Enrolment faces into the Vault,
/// backfilling BLAKE3 hashes for photos and updating each row immediately so
/// interruption resumes cleanly.
pub fn migrate_vault_assets<F>(
    vault: &mut OpenedVault,
    safety_backup_path: Option<PathBuf>,
    on_progress: F,
) -> Result<MigrationReport, String>
where
    F: FnMut(&MigrationProgress),
{
    migrate_vault_assets_with_cancel(vault, safety_backup_path, None, on_progress)
}

pub fn migrate_vault_assets_with_cancel<F>(
    vault: &mut OpenedVault,
    safety_backup_path: Option<PathBuf>,
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<MigrationReport, String>
where
    F: FnMut(&MigrationProgress),
{
    let legacy_photos = query_legacy_rows(&vault.conn, "SELECT id, path FROM photos ORDER BY id")?;
    let unhashed_managed_photos = query_unhashed_managed_photos(&vault.conn)?;
    let legacy_students = query_legacy_rows(
        &vault.conn,
        "SELECT id, picture_path FROM students WHERE picture_path IS NOT NULL ORDER BY id",
    )?;
    let legacy_activities = query_legacy_rows(
        &vault.conn,
        "SELECT id, picture_path FROM activities WHERE picture_path IS NOT NULL ORDER BY id",
    )?;
    let legacy_faces = query_legacy_rows(
        &vault.conn,
        "SELECT id, source_path FROM faces WHERE source_path IS NOT NULL ORDER BY id",
    )?;

    let total = legacy_photos.len()
        + legacy_students.len()
        + legacy_activities.len()
        + legacy_faces.len();

    let mut report = MigrationReport {
        vault_path: vault.root.to_string_lossy().into_owned(),
        safety_backup_path: safety_backup_path.map(|p| p.to_string_lossy().into_owned()),
        ..Default::default()
    };

    let mut progress = MigrationProgress {
        completed: 0,
        total,
        migrated: 0,
        missing: 0,
        current_file: None,
    };
    on_progress(&progress);

    let mut cancelled = false;

    // 1. Backfill BLAKE3 hashes for already-managed photos missing a hash.
    for (id, rel_path) in unhashed_managed_photos {
        if is_cancelled(cancel) {
            cancelled = true;
            break;
        }
        let abs = vault.resolve(&rel_path);
        if abs.is_file() {
            let hash = hash_file_blake3_allow_symlinks(&abs)?;
            vault
                .conn
                .execute(
                    "UPDATE photos SET content_hash = ?1 WHERE id = ?2",
                    params![hash, id],
                )
                .map_err(|error| error.to_string())?;
            report.hashes_backfilled += 1;
        }
    }

    // 2. Activity photos -> assets/photos/<id>/<filename> + BLAKE3 hash.
    if !cancelled {
        for (id, legacy_path) in legacy_photos {
            if is_cancelled(cancel) {
                cancelled = true;
                break;
            }
            let src = Path::new(&legacy_path);
            let display_name = display_file_name(src, &legacy_path);
            progress.current_file = Some(display_name.clone());

            if !src.is_file() {
                report.missing_files.push(MissingMigrationFile {
                    kind: MigratedAssetKind::Photo,
                    file_name: display_name,
                    path: legacy_path,
                });
                progress.missing += 1;
                progress.completed += 1;
                on_progress(&progress);
                continue;
            }

            let file_name = sanitize_filename(&display_name);
            let rel_path = format!("{ASSETS_DIR_NAME}/photos/{id}/{file_name}");
            let abs_dst = vault.root.join(&rel_path);
            let (_bytes, content_hash) = copy_and_verify_allow_symlinks(src, &abs_dst)?;

            if let Err(error) = vault.conn.execute(
                "UPDATE photos SET path = ?1, content_hash = ?2 WHERE id = ?3",
                params![&rel_path, &content_hash, id],
            ) {
                let _ = fs::remove_file(&abs_dst);
                return Err(error.to_string());
            }

            report.photos_migrated += 1;
            report.hashes_backfilled += 1;
            progress.migrated += 1;
            progress.completed += 1;
            on_progress(&progress);
        }
    }

    // 3. Student pictures -> assets/avatars/<id>/<token>/<filename>.
    if !cancelled {
        let migrated = migrate_media_rows(
            vault,
            legacy_students,
            MigratedAssetKind::StudentPicture,
            MediaKind::Avatar,
            "UPDATE students SET picture_path = ?1 WHERE id = ?2",
            cancel,
            &mut cancelled,
            &mut report.missing_files,
            &mut progress,
            &mut on_progress,
        )?;
        report.student_pictures_migrated += migrated;
    }

    // 4. Activity covers -> assets/covers/<id>/<token>/<filename>.
    if !cancelled {
        let migrated = migrate_media_rows(
            vault,
            legacy_activities,
            MigratedAssetKind::ActivityCover,
            MediaKind::Cover,
            "UPDATE activities SET picture_path = ?1 WHERE id = ?2",
            cancel,
            &mut cancelled,
            &mut report.missing_files,
            &mut progress,
            &mut on_progress,
        )?;
        report.activity_covers_migrated += migrated;
    }

    // 5. Enrolment faces -> assets/enrolments/<id>/<filename>.
    if !cancelled {
        let migrated = migrate_media_rows(
            vault,
            legacy_faces,
            MigratedAssetKind::EnrolmentFace,
            MediaKind::Enrolment,
            "UPDATE faces SET source_path = ?1 WHERE id = ?2",
            cancel,
            &mut cancelled,
            &mut report.missing_files,
            &mut progress,
            &mut on_progress,
        )?;
        report.enrolment_faces_migrated += migrated;
    }

    if !cancelled {
        set_migration_in_progress(&vault.conn, false)?;
    }

    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn migrate_media_rows<F>(
    vault: &OpenedVault,
    rows: Vec<(i64, String)>,
    asset_kind: MigratedAssetKind,
    media_kind: MediaKind,
    update_sql: &str,
    cancel: Option<&AtomicBool>,
    cancelled: &mut bool,
    missing_files: &mut Vec<MissingMigrationFile>,
    progress: &mut MigrationProgress,
    on_progress: &mut F,
) -> Result<usize, String>
where
    F: FnMut(&MigrationProgress),
{
    let mut migrated = 0usize;
    for (id, legacy_path) in rows {
        if is_cancelled(cancel) {
            *cancelled = true;
            break;
        }
        let src = Path::new(&legacy_path);
        let display_name = display_file_name(src, &legacy_path);
        progress.current_file = Some(display_name.clone());

        if !src.is_file() {
            missing_files.push(MissingMigrationFile {
                kind: asset_kind,
                file_name: display_name,
                path: legacy_path,
            });
            progress.missing += 1;
            progress.completed += 1;
            on_progress(progress);
            continue;
        }

        let rel_path = copy_managed_media(&vault.root, media_kind, id, src)?;
        if let Err(error) = vault.conn.execute(update_sql, params![&rel_path, id]) {
            remove_managed_media(&vault.root, &rel_path);
            return Err(error.to_string());
        }

        migrated += 1;
        progress.migrated += 1;
        progress.completed += 1;
        on_progress(progress);
    }
    Ok(migrated)
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

fn sidecar_path(base: &Path, suffix: &str) -> PathBuf {
    let mut os = base.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn display_file_name(path: &Path, fallback: &str) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| fallback.to_string())
}

fn query_legacy_rows(conn: &Connection, sql: &str) -> Result<Vec<(i64, String)>, String> {
    let mut stmt = conn.prepare(sql).map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
        .map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, path) = row.map_err(|error| error.to_string())?;
        if is_legacy_external_path(&path) {
            out.push((id, path));
        }
    }
    Ok(out)
}

fn query_unhashed_managed_photos(conn: &Connection) -> Result<Vec<(i64, String)>, String> {
    let mut stmt = conn
        .prepare("SELECT id, path FROM photos WHERE content_hash IS NULL ORDER BY id")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
        .map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, path) = row.map_err(|error| error.to_string())?;
        if !is_legacy_external_path(&path) {
            out.push((id, path));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::intake::hash_file_blake3;
    use crate::vault::{discover, open_existing_vault, VaultDiscovery, LEGACY_DB_NAME};
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-migration-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Creates a realistic legacy v4 Application Support database (`checklist.db`)
    /// referencing external files across all four image types.
    fn create_legacy_v4_db(path: &Path) -> Connection {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE students (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 name         TEXT NOT NULL,
                 picture_path TEXT,
                 active       INTEGER NOT NULL DEFAULT 1,
                 face_consent INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE semesters (
                 id         INTEGER PRIMARY KEY AUTOINCREMENT,
                 name       TEXT NOT NULL,
                 start_date TEXT,
                 end_date   TEXT
             );
             CREATE TABLE categories (
                 id       INTEGER PRIMARY KEY AUTOINCREMENT,
                 name     TEXT NOT NULL UNIQUE,
                 position INTEGER NOT NULL
             );
             CREATE TABLE activities (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 name         TEXT NOT NULL,
                 description  TEXT,
                 picture_path TEXT,
                 date         TEXT NOT NULL,
                 semester_id  INTEGER REFERENCES semesters(id),
                 category_id  INTEGER REFERENCES categories(id)
             );
             CREATE TABLE roster (
                 activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
                 student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 photo_count INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (activity_id, student_id)
             );
             CREATE TABLE photos (
                 id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                 activity_id        INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
                 path               TEXT NOT NULL,
                 face_state         TEXT,
                 unreadable_reason  TEXT,
                 analysed_model     TEXT,
                 UNIQUE (activity_id, path)
             );
             CREATE TABLE faces (
                 id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                 photo_id           INTEGER REFERENCES photos(id) ON DELETE CASCADE,
                 student_id         INTEGER REFERENCES students(id) ON DELETE CASCADE,
                 box_x              REAL NOT NULL,
                 box_y              REAL NOT NULL,
                 box_w              REAL NOT NULL,
                 box_h              REAL NOT NULL,
                 score              REAL NOT NULL,
                 embedding          BLOB,
                 matched_student_id INTEGER REFERENCES students(id) ON DELETE SET NULL,
                 source_path        TEXT,
                 model              TEXT NOT NULL,
                 dismissed          INTEGER NOT NULL DEFAULT 0,
                 created_at         TEXT NOT NULL DEFAULT (datetime('now')),
                 CHECK ((photo_id IS NULL) <> (student_id IS NULL))
             );
             CREATE TABLE photo_tags (
                 photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 face_id    INTEGER REFERENCES faces(id) ON DELETE SET NULL,
                 source     TEXT NOT NULL DEFAULT 'manual',
                 PRIMARY KEY (photo_id, student_id)
             );
             CREATE TABLE face_references (
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 face_id    INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
                 added_at   TEXT NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (student_id, face_id)
             );
             CREATE TABLE face_rejections (
                 face_id    INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 PRIMARY KEY (face_id, student_id)
             );
             CREATE TABLE face_jobs (
                 activity_id     INTEGER PRIMARY KEY REFERENCES activities(id) ON DELETE CASCADE,
                 status          TEXT NOT NULL DEFAULT 'idle',
                 cursor_photo_id INTEGER NOT NULL DEFAULT 0,
                 message         TEXT,
                 updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE report_selections (
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                 PRIMARY KEY (student_id, photo_id)
             );
             CREATE TABLE report_done (
                 student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 semester_id INTEGER NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
                 PRIMARY KEY (student_id, semester_id)
             );
             CREATE TABLE report_notices (
                 id         INTEGER PRIMARY KEY AUTOINCREMENT,
                 message    TEXT NOT NULL,
                 created_at TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE settings (
                 key   TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             PRAGMA user_version = 4;",
        )
        .unwrap();
        conn
    }

    #[test]
    fn full_four_type_migration_copies_verifies_backfills_blake3_and_preserves_legacy_db_and_originals()
    {
        let root = scratch_dir("full-four-types");
        let app_data = root.join("app-data");
        let pre_migration = app_data.join("pre-migration");
        let vault_dir = root.join("My Vault");
        let external = root.join("Desktop");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&external).unwrap();

        let photo1 = external.join("trip-1.jpg");
        let photo2 = external.join("trip-2.heic");
        let avatar = external.join("ada-avatar.png");
        let cover = external.join("science-cover.jpg");
        let enrolment = external.join("ada-enrol.jpg");
        fs::write(&photo1, b"photo-one-bytes-12345").unwrap();
        fs::write(&photo2, b"photo-two-heic-bytes-67890").unwrap();
        fs::write(&avatar, b"avatar-png-bytes").unwrap();
        fs::write(&cover, b"cover-jpg-bytes").unwrap();
        fs::write(&enrolment, b"enrolment-face-bytes").unwrap();

        let legacy_db = app_data.join(LEGACY_DB_NAME);
        {
            let conn = create_legacy_v4_db(&legacy_db);
            conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
                .unwrap();
            let sem_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO students (name, picture_path, active, face_consent) VALUES ('Ada', ?1, 1, 1)",
                params![avatar.to_string_lossy().as_ref()],
            )
            .unwrap();
            let student_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO activities (name, picture_path, date, semester_id) VALUES ('Science Fair', ?1, '2026-09-10', ?2)",
                params![cover.to_string_lossy().as_ref(), sem_id],
            )
            .unwrap();
            let act_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act_id, photo1.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act_id, photo2.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score, source_path, model)
                 VALUES (NULL, ?1, 0.1, 0.2, 0.3, 0.4, 0.99, ?2, 'sface-v1')",
                params![student_id, enrolment.to_string_lossy().as_ref()],
            )
            .unwrap();
        }
        let legacy_bytes_before = fs::read(&legacy_db).unwrap();
        let legacy_hash_before = hash_file_blake3(&legacy_db).unwrap();

        assert_eq!(
            discover(&app_data).unwrap(),
            VaultDiscovery::NeedsMigration {
                legacy_db_path: legacy_db.clone()
            }
        );

        let (mut vault, safety_path) =
            initialize_migrated_vault(&app_data, &legacy_db, &vault_dir, &pre_migration).unwrap();

        assert!(safety_path.is_file(), "pre-migration safety copy must exist");
        assert!(is_migration_in_progress(&vault.conn).unwrap());
        assert_eq!(
            discover(&app_data).unwrap(),
            VaultDiscovery::Ready {
                vault_path: vault_dir.clone()
            }
        );

        let mut progress_events = Vec::new();
        let report = migrate_vault_assets(&mut vault, Some(safety_path.clone()), |p| {
            progress_events.push(p.clone());
        })
        .unwrap();

        assert_eq!(report.photos_migrated, 2);
        assert_eq!(report.student_pictures_migrated, 1);
        assert_eq!(report.activity_covers_migrated, 1);
        assert_eq!(report.enrolment_faces_migrated, 1);
        assert_eq!(report.hashes_backfilled, 2);
        assert!(report.missing_files.is_empty());
        assert!(!is_migration_in_progress(&vault.conn).unwrap());
        assert_eq!(progress_events.last().unwrap().completed, 5);
        assert_eq!(progress_events.last().unwrap().total, 5);

        // Verify all 4 tables now hold vault-relative paths & byte-verified files on disk.
        let photo_rows: Vec<(i64, String, Option<String>)> = vault
            .conn
            .prepare("SELECT id, path, content_hash FROM photos ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(photo_rows.len(), 2);
        for (idx, (id, rel, hash)) in photo_rows.iter().enumerate() {
            assert!(rel.starts_with(&format!("assets/photos/{id}/")));
            assert!(!Path::new(rel).is_absolute());
            let abs = vault.resolve(rel);
            assert!(abs.is_file());
            let expected_bytes = if idx == 0 {
                &b"photo-one-bytes-12345"[..]
            } else {
                &b"photo-two-heic-bytes-67890"[..]
            };
            assert_eq!(fs::read(&abs).unwrap(), expected_bytes);
            assert_eq!(
                hash.as_deref(),
                Some(hash_file_blake3(&abs).unwrap().as_str())
            );
        }

        let avatar_rel: String = vault
            .conn
            .query_row("SELECT picture_path FROM students LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert!(avatar_rel.starts_with("assets/avatars/"));
        assert_eq!(fs::read(vault.resolve(&avatar_rel)).unwrap(), b"avatar-png-bytes");

        let cover_rel: String = vault
            .conn
            .query_row("SELECT picture_path FROM activities LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert!(cover_rel.starts_with("assets/covers/"));
        assert_eq!(fs::read(vault.resolve(&cover_rel)).unwrap(), b"cover-jpg-bytes");

        let enrol_rel: String = vault
            .conn
            .query_row("SELECT source_path FROM faces LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert!(enrol_rel.starts_with("assets/enrolments/"));
        assert_eq!(
            fs::read(vault.resolve(&enrol_rel)).unwrap(),
            b"enrolment-face-bytes"
        );

        // Legacy Application Support DB and all original external files remain completely intact.
        assert_eq!(fs::read(&legacy_db).unwrap(), legacy_bytes_before);
        assert_eq!(hash_file_blake3(&legacy_db).unwrap(), legacy_hash_before);
        assert_eq!(fs::read(&photo1).unwrap(), b"photo-one-bytes-12345");
        assert_eq!(fs::read(&photo2).unwrap(), b"photo-two-heic-bytes-67890");
        assert_eq!(fs::read(&avatar).unwrap(), b"avatar-png-bytes");
        assert_eq!(fs::read(&cover).unwrap(), b"cover-jpg-bytes");
        assert_eq!(fs::read(&enrolment).unwrap(), b"enrolment-face-bytes");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_external_files_are_skipped_without_aborting_and_reported_by_name_and_path() {
        let root = scratch_dir("missing-files");
        let app_data = root.join("app-data");
        let pre_migration = app_data.join("pre-migration");
        let vault_dir = root.join("Vault");
        let external = root.join("External");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&external).unwrap();

        let existing_photo = external.join("present.jpg");
        fs::write(&existing_photo, b"present-photo").unwrap();
        let missing_photo = external.join("gone-photo.jpg");
        let missing_avatar = external.join("gone-avatar.png");
        let missing_cover = external.join("gone-cover.jpg");
        let missing_enrolment = external.join("gone-enrol.jpg");

        let legacy_db = app_data.join(LEGACY_DB_NAME);
        {
            let conn = create_legacy_v4_db(&legacy_db);
            conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
                .unwrap();
            let sem_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO students (name, picture_path) VALUES ('Grace', ?1)",
                params![missing_avatar.to_string_lossy().as_ref()],
            )
            .unwrap();
            let student_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO activities (name, picture_path, date, semester_id) VALUES ('Art Day', ?1, '2026-09-11', ?2)",
                params![missing_cover.to_string_lossy().as_ref(), sem_id],
            )
            .unwrap();
            let act_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act_id, missing_photo.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act_id, existing_photo.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score, source_path, model)
                 VALUES (NULL, ?1, 0.1, 0.1, 0.2, 0.2, 0.9, ?2, 'sface-v1')",
                params![student_id, missing_enrolment.to_string_lossy().as_ref()],
            )
            .unwrap();
        }

        let (mut vault, safety) =
            initialize_migrated_vault(&app_data, &legacy_db, &vault_dir, &pre_migration).unwrap();
        let report = migrate_vault_assets(&mut vault, Some(safety), |_| {}).unwrap();

        assert_eq!(report.photos_migrated, 1);
        assert_eq!(report.student_pictures_migrated, 0);
        assert_eq!(report.activity_covers_migrated, 0);
        assert_eq!(report.enrolment_faces_migrated, 0);
        assert_eq!(report.missing_files.len(), 4);

        assert_eq!(
            report.missing_files,
            vec![
                MissingMigrationFile {
                    kind: MigratedAssetKind::Photo,
                    file_name: "gone-photo.jpg".to_string(),
                    path: missing_photo.to_string_lossy().into_owned(),
                },
                MissingMigrationFile {
                    kind: MigratedAssetKind::StudentPicture,
                    file_name: "gone-avatar.png".to_string(),
                    path: missing_avatar.to_string_lossy().into_owned(),
                },
                MissingMigrationFile {
                    kind: MigratedAssetKind::ActivityCover,
                    file_name: "gone-cover.jpg".to_string(),
                    path: missing_cover.to_string_lossy().into_owned(),
                },
                MissingMigrationFile {
                    kind: MigratedAssetKind::EnrolmentFace,
                    file_name: "gone-enrol.jpg".to_string(),
                    path: missing_enrolment.to_string_lossy().into_owned(),
                },
            ]
        );

        // Missing photo row stays flagged cleanly as missing (exists = false),
        // while the present photo migrated cleanly (exists = true).
        let stored_paths: Vec<String> = vault
            .conn
            .prepare("SELECT path FROM photos ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert!(!vault.resolve(&stored_paths[0]).is_file());
        assert!(vault.resolve(&stored_paths[1]).is_file());
        assert!(!is_migration_in_progress(&vault.conn).unwrap());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn interrupted_migration_resumes_only_remaining_paths_without_duplicating_migrated_files() {
        let root = scratch_dir("resumable-migration");
        let app_data = root.join("app-data");
        let pre_migration = app_data.join("pre-migration");
        let vault_dir = root.join("Vault");
        let external = root.join("External");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&external).unwrap();

        let p1 = external.join("p1.jpg");
        let p2 = external.join("p2.jpg");
        let p3 = external.join("p3.jpg");
        let avatar = external.join("avatar.png");
        fs::write(&p1, b"bytes-1").unwrap();
        fs::write(&p2, b"bytes-2").unwrap();
        fs::write(&p3, b"bytes-3").unwrap();
        fs::write(&avatar, b"avatar-bytes").unwrap();

        let legacy_db = app_data.join(LEGACY_DB_NAME);
        {
            let conn = create_legacy_v4_db(&legacy_db);
            conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
                .unwrap();
            let sem_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO students (name, picture_path) VALUES ('Ada', ?1)",
                params![avatar.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO activities (name, date, semester_id) VALUES ('Trip', '2026-09-10', ?1)",
                params![sem_id],
            )
            .unwrap();
            let act_id = conn.last_insert_rowid();
            for p in [&p1, &p2, &p3] {
                conn.execute(
                    "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                    params![act_id, p.to_string_lossy().as_ref()],
                )
                .unwrap();
            }
        }

        // First run: simulate interruption after 2 items complete.
        {
            let (mut vault, safety) =
                initialize_migrated_vault(&app_data, &legacy_db, &vault_dir, &pre_migration)
                    .unwrap();
            let cancel = AtomicBool::new(false);
            let partial =
                migrate_vault_assets_with_cancel(&mut vault, Some(safety), Some(&cancel), |p| {
                    if p.completed >= 2 {
                        cancel.store(true, Ordering::Relaxed);
                    }
                })
                .unwrap();

            assert_eq!(partial.photos_migrated, 2);
            assert_eq!(partial.student_pictures_migrated, 0);
            assert!(is_migration_in_progress(&vault.conn).unwrap());
        }

        // Reopening detects the interrupted migration and reports 2 remaining paths.
        assert_eq!(check_incomplete_migration(&vault_dir).unwrap(), Some(2));

        let mut reopened = open_existing_vault(&app_data, &vault_dir, None).unwrap();
        let before_resume_paths: Vec<String> = reopened
            .conn
            .prepare("SELECT path FROM photos ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert!(!is_legacy_external_path(&before_resume_paths[0]));
        assert!(!is_legacy_external_path(&before_resume_paths[1]));
        assert!(is_legacy_external_path(&before_resume_paths[2]));

        // Resume: migrates ONLY the remaining 1 photo and 1 student picture.
        let resumed = migrate_vault_assets(&mut reopened, None, |_| {}).unwrap();
        assert_eq!(resumed.photos_migrated, 1);
        assert_eq!(resumed.student_pictures_migrated, 1);
        assert_eq!(resumed.activity_covers_migrated, 0);
        assert_eq!(resumed.enrolment_faces_migrated, 0);
        assert!(resumed.missing_files.is_empty());
        assert!(!is_migration_in_progress(&reopened.conn).unwrap());
        assert_eq!(check_incomplete_migration(&vault_dir).unwrap(), None);

        // Already-migrated rows kept their exact vault-relative paths with no duplicate files.
        let after_resume_paths: Vec<String> = reopened
            .conn
            .prepare("SELECT path FROM photos ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(after_resume_paths[0], before_resume_paths[0]);
        assert_eq!(after_resume_paths[1], before_resume_paths[1]);
        assert!(!is_legacy_external_path(&after_resume_paths[2]));

        let photo_dirs = fs::read_dir(vault_dir.join("assets/photos"))
            .unwrap()
            .count();
        assert_eq!(photo_dirs, 3);

        // Running again is a pure idempotent no-op.
        let noop = migrate_vault_assets(&mut reopened, None, |_| {}).unwrap();
        assert_eq!(noop.photos_migrated, 0);
        assert_eq!(noop.student_pictures_migrated, 0);
        assert_eq!(noop.hashes_backfilled, 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn migration_backfills_blake3_hash_for_already_managed_photo_missing_hash() {
        let root = scratch_dir("backfill-hash");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = crate::vault::init_new_vault(&app_data, &vault_dir).unwrap();

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem_id = vault.conn.last_insert_rowid();
        let act_id =
            db::create_activity(&vault.conn, "Trip", None, None, "2026-09-10", sem_id, None)
                .unwrap();

        let rel = "assets/photos/1/existing.jpg";
        let abs = vault.resolve(rel);
        fs::create_dir_all(abs.parent().unwrap()).unwrap();
        fs::write(&abs, b"managed-without-hash").unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photos (id, activity_id, path, content_hash) VALUES (1, ?1, ?2, NULL)",
                params![act_id, rel],
            )
            .unwrap();

        let report = migrate_vault_assets(&mut vault, None, |_| {}).unwrap();
        assert_eq!(report.photos_migrated, 0);
        assert_eq!(report.hashes_backfilled, 1);

        let hash: Option<String> = vault
            .conn
            .query_row("SELECT content_hash FROM photos WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            hash.as_deref(),
            Some(hash_file_blake3(&abs).unwrap().as_str())
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn initialize_migrated_vault_refuses_existing_vault_without_touching_legacy_db() {
        let root = scratch_dir("refuse-existing");
        let app_data = root.join("app-data");
        let pre_migration = app_data.join("pre-migration");
        let existing_vault = root.join("Existing Vault");
        fs::create_dir_all(&app_data).unwrap();

        // Create an existing Vault first (with a temporary separate app_data so we don't write config yet).
        let other_app_data = root.join("other-app-data");
        let _existing = crate::vault::init_new_vault(&other_app_data, &existing_vault).unwrap();

        let legacy_db = app_data.join(LEGACY_DB_NAME);
        {
            let conn = create_legacy_v4_db(&legacy_db);
            conn.execute("INSERT INTO students (name) VALUES ('Ada')", [])
                .unwrap();
        }

        let err = initialize_migrated_vault(&app_data, &legacy_db, &existing_vault, &pre_migration)
            .err()
            .unwrap();
        assert!(err.contains("already contains a Vault"));
        assert!(legacy_db.is_file());
        assert!(!crate::vault::config_path(&app_data).exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn migration_follows_symlinks_to_regular_files_across_all_asset_types() {
        use std::os::unix::fs::symlink;

        let root = scratch_dir("symlink-migration");
        let app_data = root.join("app-data");
        let pre_migration = app_data.join("pre-migration");
        let vault_dir = root.join("Vault");
        let external = root.join("External");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&external).unwrap();

        let real_photo = external.join("real_photo.jpg");
        let real_avatar = external.join("real_avatar.jpg");
        let real_cover = external.join("real_cover.jpg");
        let real_enrol = external.join("real_enrol.jpg");
        fs::write(&real_photo, b"symlink-photo-bytes").unwrap();
        fs::write(&real_avatar, b"symlink-avatar-bytes").unwrap();
        fs::write(&real_cover, b"symlink-cover-bytes").unwrap();
        fs::write(&real_enrol, b"symlink-enrol-bytes").unwrap();

        let link_photo = external.join("link_photo.jpg");
        let link_avatar = external.join("link_avatar.jpg");
        let link_cover = external.join("link_cover.jpg");
        let link_enrol = external.join("link_enrol.jpg");
        symlink(&real_photo, &link_photo).unwrap();
        symlink(&real_avatar, &link_avatar).unwrap();
        symlink(&real_cover, &link_cover).unwrap();
        symlink(&real_enrol, &link_enrol).unwrap();

        let legacy_db = app_data.join(LEGACY_DB_NAME);
        {
            let conn = create_legacy_v4_db(&legacy_db);
            conn.execute(
                "INSERT INTO students (name, picture_path) VALUES ('Ada', ?1)",
                params![link_avatar.to_string_lossy().as_ref()],
            )
            .unwrap();
            let sid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO activities (name, picture_path, date) VALUES ('Art', ?1, '2026-09-01')",
                params![link_cover.to_string_lossy().as_ref()],
            )
            .unwrap();
            let aid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![aid, link_photo.to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO faces (student_id, box_x, box_y, box_w, box_h, score, source_path, model)
                 VALUES (?1, 0.1, 0.1, 0.2, 0.2, 0.9, ?2, 'm1')",
                params![sid, link_enrol.to_string_lossy().as_ref()],
            )
            .unwrap();
        }

        let (mut vault, safety) =
            initialize_migrated_vault(&app_data, &legacy_db, &vault_dir, &pre_migration).unwrap();
        let report = migrate_vault_assets(&mut vault, Some(safety), |_| {}).unwrap();

        assert_eq!(report.photos_migrated, 1);
        assert_eq!(report.student_pictures_migrated, 1);
        assert_eq!(report.activity_covers_migrated, 1);
        assert_eq!(report.enrolment_faces_migrated, 1);
        assert!(report.missing_files.is_empty());

        fs::remove_dir_all(&root).unwrap();
    }
}
