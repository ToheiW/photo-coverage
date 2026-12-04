use crate::db;
use crate::models::Student;
use crate::vault::intake::{copy_and_verify, sanitize_filename};
use crate::vault::photos::unassign_photos_in_tx;
use crate::vault::{resolve_path, to_vault_relative, OpenedVault, ASSETS_DIR_NAME};
use rusqlite::{params, OptionalExtension};
use std::fs;
use std::path::{Component, Path};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const AVATARS_SUBDIR: &str = "avatars";
pub const COVERS_SUBDIR: &str = "covers";
pub const ENROLMENTS_SUBDIR: &str = "enrolments";

static COPY_NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Avatar,
    Cover,
    Enrolment,
}

impl MediaKind {
    pub fn subdir(self) -> &'static str {
        match self {
            MediaKind::Avatar => AVATARS_SUBDIR,
            MediaKind::Cover => COVERS_SUBDIR,
            MediaKind::Enrolment => ENROLMENTS_SUBDIR,
        }
    }
}

fn next_copy_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = COPY_NONCE.fetch_add(1, Ordering::Relaxed);
    format!("{nanos:x}-{seq}")
}

/// Copies and byte-verifies `source` into the Vault under an ID-scoped managed
/// media path, returning the portable forward-slash vault-relative path.
/// Leaves `source` untouched on disk.
pub fn copy_managed_media(
    vault_root: &Path,
    kind: MediaKind,
    owner_id: i64,
    source: &Path,
) -> Result<String, String> {
    let raw_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("photo.jpg");
    let file_name = sanitize_filename(raw_name);
    let subdir = kind.subdir();

    let rel_path = match kind {
        MediaKind::Avatar | MediaKind::Cover => {
            let token = next_copy_token();
            format!("{ASSETS_DIR_NAME}/{subdir}/{owner_id}/{token}/{file_name}")
        }
        MediaKind::Enrolment => {
            format!("{ASSETS_DIR_NAME}/{subdir}/{owner_id}/{file_name}")
        }
    };

    let abs_dst = vault_root.join(&rel_path);
    if let Err(error) = copy_and_verify(source, &abs_dst) {
        remove_empty_ancestors(abs_dst.parent(), &vault_root.join(ASSETS_DIR_NAME).join(subdir));
        return Err(error);
    }

    Ok(rel_path)
}

/// Returns true iff `stored` is a safe vault-relative path inside one of the
/// managed media namespaces (`assets/avatars/`, `assets/covers/`, `assets/enrolments/`).
pub fn is_managed_media_path(stored: &str) -> bool {
    if stored.is_empty() || stored.contains('\0') || stored.contains('\\') || stored.starts_with('/')
    {
        return false;
    }
    let path = Path::new(stored);
    if path.is_absolute() {
        return false;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy()),
            _ => return false,
        }
    }
    parts.len() >= 4
        && parts[0] == ASSETS_DIR_NAME
        && matches!(
            parts[1].as_ref(),
            AVATARS_SUBDIR | COVERS_SUBDIR | ENROLMENTS_SUBDIR
        )
}

/// Permanently deletes a managed avatar, cover, or Enrolment face file from
/// the Vault (never via OS Trash) and prunes empty parent folders up to the
/// namespace root. Silently ignores non-managed or external paths.
pub fn remove_managed_media(vault_root: &Path, stored: &str) {
    if !is_managed_media_path(stored) {
        return;
    }
    let abs = vault_root.join(stored);
    let _ = fs::remove_file(&abs);
    if let Some(namespace) = stored.split('/').nth(1) {
        let stop_at = vault_root.join(ASSETS_DIR_NAME).join(namespace);
        remove_empty_ancestors(abs.parent(), &stop_at);
    }
}

fn remove_empty_ancestors(mut dir: Option<&Path>, stop_at: &Path) {
    while let Some(current) = dir {
        if current == stop_at || !current.starts_with(stop_at) {
            break;
        }
        if fs::remove_dir(current).is_err() {
            break;
        }
        dir = current.parent();
    }
}

/// Returns true if `incoming` refers to the same file as `existing_stored`
/// (whether `incoming` is vault-relative or an absolute path inside the Vault).
pub fn paths_match(vault_root: &Path, existing_stored: &str, incoming: &str) -> bool {
    if existing_stored == incoming {
        return true;
    }
    if let Some(rel) = to_vault_relative(vault_root, Path::new(incoming)) {
        if rel == existing_stored {
            return true;
        }
    }
    let existing_abs = resolve_path(vault_root, existing_stored);
    let incoming_abs = resolve_path(vault_root, incoming);
    if existing_abs == incoming_abs {
        return true;
    }
    match (fs::canonicalize(&existing_abs), fs::canonicalize(&incoming_abs)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn clean_opt(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

struct StagedReplacement {
    next_stored: Option<String>,
    newly_copied: Option<String>,
    superseded: Option<String>,
}

impl StagedReplacement {
    fn rollback(&self, vault_root: &Path) {
        if let Some(ref copied) = self.newly_copied {
            remove_managed_media(vault_root, copied);
        }
    }

    fn commit_cleanup(&self, vault_root: &Path) {
        if let Some(ref old) = self.superseded {
            remove_managed_media(vault_root, old);
        }
    }
}

fn stage_replacement_media(
    vault_root: &Path,
    kind: MediaKind,
    owner_id: i64,
    old_stored: Option<String>,
    incoming: Option<&str>,
) -> Result<StagedReplacement, String> {
    let incoming = clean_opt(incoming);
    match (old_stored, incoming) {
        (Some(existing), Some(next)) if paths_match(vault_root, &existing, next) => {
            Ok(StagedReplacement {
                next_stored: Some(existing),
                newly_copied: None,
                superseded: None,
            })
        }
        (old, None) => Ok(StagedReplacement {
            next_stored: None,
            newly_copied: None,
            superseded: old,
        }),
        (old, Some(src)) => {
            let source_path = resolve_path(vault_root, src);
            let rel = copy_managed_media(vault_root, kind, owner_id, &source_path)?;
            Ok(StagedReplacement {
                next_stored: Some(rel.clone()),
                newly_copied: Some(rel),
                superseded: old,
            })
        }
    }
}

pub fn create_student(
    vault: &mut OpenedVault,
    name: &str,
    picture_path: Option<&str>,
) -> Result<Student, String> {
    let vault_root = vault.root.clone();
    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO students (name, picture_path) VALUES (?1, NULL)",
        params![name],
    )
    .map_err(|error| error.to_string())?;
    let id = tx.last_insert_rowid();

    let copied = if let Some(src) = clean_opt(picture_path) {
        let source_path = resolve_path(&vault_root, src);
        let rel = copy_managed_media(&vault_root, MediaKind::Avatar, id, &source_path)?;
        if let Err(error) = tx.execute(
            "UPDATE students SET picture_path = ?1 WHERE id = ?2",
            params![&rel, id],
        ) {
            remove_managed_media(&vault_root, &rel);
            return Err(error.to_string());
        }
        Some(rel)
    } else {
        None
    };

    if let Err(error) = tx.commit() {
        if let Some(ref rel) = copied {
            remove_managed_media(&vault_root, rel);
        }
        return Err(error.to_string());
    }

    Ok(Student {
        id,
        name: name.to_string(),
        picture_path: vault.resolve_optional(copied),
        active: true,
    })
}

pub fn update_student(
    vault: &mut OpenedVault,
    id: i64,
    name: &str,
    picture_path: Option<&str>,
    active: bool,
) -> Result<(), String> {
    let old_stored: Option<Option<String>> = vault
        .conn
        .query_row(
            "SELECT picture_path FROM students WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(old_stored) = old_stored else {
        return Err("That student no longer exists.".to_string());
    };

    let staged = stage_replacement_media(
        &vault.root,
        MediaKind::Avatar,
        id,
        old_stored,
        picture_path,
    )?;

    let result = vault.conn.execute(
        "UPDATE students SET name = ?2, picture_path = ?3, active = ?4 WHERE id = ?1",
        params![id, name, staged.next_stored.as_deref(), active],
    );

    match result {
        Ok(0) => {
            staged.rollback(&vault.root);
            Err("That student no longer exists.".to_string())
        }
        Ok(_) => {
            staged.commit_cleanup(&vault.root);
            Ok(())
        }
        Err(error) => {
            staged.rollback(&vault.root);
            Err(error.to_string())
        }
    }
}

pub fn create_activity(
    vault: &mut OpenedVault,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
    semester_id: i64,
    category_id: Option<i64>,
) -> Result<i64, String> {
    let vault_root = vault.root.clone();
    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO activities (name, description, picture_path, date, semester_id, category_id)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
        params![name, description, date, semester_id, category_id],
    )
    .map_err(|error| error.to_string())?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO roster (activity_id, student_id) SELECT ?1, id FROM students WHERE active = 1",
        params![id],
    )
    .map_err(|error| error.to_string())?;

    let copied = if let Some(src) = clean_opt(picture_path) {
        let source_path = resolve_path(&vault_root, src);
        let rel = copy_managed_media(&vault_root, MediaKind::Cover, id, &source_path)?;
        if let Err(error) = tx.execute(
            "UPDATE activities SET picture_path = ?1 WHERE id = ?2",
            params![&rel, id],
        ) {
            remove_managed_media(&vault_root, &rel);
            return Err(error.to_string());
        }
        Some(rel)
    } else {
        None
    };

    if let Err(error) = tx.commit() {
        if let Some(ref rel) = copied {
            remove_managed_media(&vault_root, rel);
        }
        return Err(error.to_string());
    }

    Ok(id)
}

pub fn update_activity(
    vault: &mut OpenedVault,
    id: i64,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
    semester_id: i64,
    category_id: Option<i64>,
) -> Result<(), String> {
    let old_stored: Option<Option<String>> = vault
        .conn
        .query_row(
            "SELECT picture_path FROM activities WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(old_stored) = old_stored else {
        return Err("That activity no longer exists.".to_string());
    };

    let staged = stage_replacement_media(
        &vault.root,
        MediaKind::Cover,
        id,
        old_stored,
        picture_path,
    )?;

    match db::update_activity(
        &vault.conn,
        id,
        name,
        description,
        staged.next_stored.as_deref(),
        date,
        semester_id,
        category_id,
    ) {
        Ok(()) => {
            staged.commit_cleanup(&vault.root);
            Ok(())
        }
        Err(error) => {
            staged.rollback(&vault.root);
            Err(error)
        }
    }
}

pub fn delete_activity(vault: &mut OpenedVault, id: i64) -> Result<(), String> {
    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let old_cover: Option<String> = tx
        .query_row(
            "SELECT picture_path FROM activities WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .flatten();

    let photo_ids: Vec<i64> = {
        let mut stmt = tx
            .prepare("SELECT id FROM photos WHERE activity_id = ?1")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![id], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    // Move all of the activity's photos safely to Unassigned (clearing their
    // Report selections with notice, activity tags, faces, and face state)
    // without touching any photo files on disk.
    unassign_photos_in_tx(&tx, &photo_ids)?;

    tx.execute("DELETE FROM activities WHERE id = ?1", params![id])
        .map_err(|error| error.to_string())?;
    tx.commit().map_err(|error| error.to_string())?;

    if let Some(cover) = old_cover {
        remove_managed_media(&vault.root, &cover);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports;
    use crate::vault::init_new_vault;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-media-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_managed_media_copies_and_verifies_into_namespaced_vault_relative_paths() {
        let root = scratch_dir("copy-primitives");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();

        let ext_dir = root.join("Downloads");
        fs::create_dir_all(&ext_dir).unwrap();
        let src = ext_dir.join("portrait.jpg");
        fs::write(&src, b"jpeg-portrait-bytes").unwrap();

        let avatar_rel = copy_managed_media(&vault.root, MediaKind::Avatar, 7, &src).unwrap();
        let cover_rel = copy_managed_media(&vault.root, MediaKind::Cover, 12, &src).unwrap();
        let enrol_rel = copy_managed_media(&vault.root, MediaKind::Enrolment, 42, &src).unwrap();

        assert!(avatar_rel.starts_with("assets/avatars/7/"));
        assert!(avatar_rel.ends_with("/portrait.jpg"));
        assert!(cover_rel.starts_with("assets/covers/12/"));
        assert!(cover_rel.ends_with("/portrait.jpg"));
        assert_eq!(enrol_rel, "assets/enrolments/42/portrait.jpg");

        assert!(is_managed_media_path(&avatar_rel));
        assert!(is_managed_media_path(&cover_rel));
        assert!(is_managed_media_path(&enrol_rel));
        assert!(!is_managed_media_path("assets/photos/1/pic.jpg"));
        assert!(!is_managed_media_path("/Users/teacher/Downloads/portrait.jpg"));
        assert!(!is_managed_media_path("../outside.jpg"));

        for rel in [&avatar_rel, &cover_rel, &enrol_rel] {
            let abs = vault.resolve(rel);
            assert!(abs.is_file());
            assert_eq!(fs::read(&abs).unwrap(), b"jpeg-portrait-bytes");
        }
        // External original is left untouched.
        assert!(src.is_file());

        // paths_match recognizes both vault-relative and resolved absolute paths.
        let abs_avatar = vault.resolve(&avatar_rel).to_string_lossy().into_owned();
        assert!(paths_match(&vault.root, &avatar_rel, &avatar_rel));
        assert!(paths_match(&vault.root, &avatar_rel, &abs_avatar));
        assert!(!paths_match(&vault.root, &avatar_rel, &src.to_string_lossy()));

        // remove_managed_media deletes managed files and prunes empty folders,
        // but never touches external files.
        remove_managed_media(&vault.root, &avatar_rel);
        assert!(!vault.resolve(&avatar_rel).exists());
        assert!(!vault.root.join("assets/avatars/7").exists());
        remove_managed_media(&vault.root, &src.to_string_lossy());
        assert!(src.is_file());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn student_picture_create_preserve_replace_and_clear_lifecycle() {
        let root = scratch_dir("student-avatar-lifecycle");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        let ext = root.join("Desktop");
        fs::create_dir_all(&ext).unwrap();
        let v1 = ext.join("ada.jpg");
        let v2 = ext.join("ada.jpg.new");
        let v2_same_name_dir = root.join("Downloads");
        fs::create_dir_all(&v2_same_name_dir).unwrap();
        let v2_same_name = v2_same_name_dir.join("ada.jpg");
        fs::write(&v1, b"avatar-v1-bytes").unwrap();
        fs::write(&v2, b"unused").unwrap();
        fs::write(&v2_same_name, b"avatar-v2-different-bytes").unwrap();

        // 1. Create student with external avatar.
        let created = create_student(&mut vault, "Ada", Some(&v1.to_string_lossy())).unwrap();
        assert_eq!(created.name, "Ada");
        assert!(created.active);
        let stored_v1: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM students WHERE id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(stored_v1.starts_with(&format!("assets/avatars/{}/", created.id)));
        assert!(!Path::new(&stored_v1).is_absolute());
        let abs_v1 = vault.resolve(&stored_v1);
        assert_eq!(
            created.picture_path.as_deref(),
            Some(abs_v1.to_string_lossy().as_ref())
        );
        assert_eq!(fs::read(&abs_v1).unwrap(), b"avatar-v1-bytes");
        assert!(v1.is_file(), "external original must stay untouched");

        // 2. Metadata-only edit passing back the resolved managed path keeps the same file.
        update_student(
            &mut vault,
            created.id,
            "Ada Lovelace",
            created.picture_path.as_deref(),
            true,
        )
        .unwrap();
        let stored_after_rename: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM students WHERE id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_after_rename, stored_v1);
        assert!(abs_v1.is_file());

        // 3. Replacing with a new image (even with the same filename) copies new & removes old.
        update_student(
            &mut vault,
            created.id,
            "Ada Lovelace",
            Some(&v2_same_name.to_string_lossy()),
            true,
        )
        .unwrap();
        let stored_v2: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM students WHERE id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(stored_v2, stored_v1);
        assert!(stored_v2.starts_with(&format!("assets/avatars/{}/", created.id)));
        let abs_v2 = vault.resolve(&stored_v2);
        assert_eq!(fs::read(&abs_v2).unwrap(), b"avatar-v2-different-bytes");
        assert!(!abs_v1.exists(), "superseded managed avatar must be removed");
        assert!(v2_same_name.is_file());

        // 4. Missing source on update fails cleanly without deleting the current managed avatar.
        let missing = ext.join("does-not-exist.jpg");
        assert!(update_student(
            &mut vault,
            created.id,
            "Ada Lovelace",
            Some(&missing.to_string_lossy()),
            true,
        )
        .is_err());
        assert!(abs_v2.is_file());

        // 5. Clearing the picture sets NULL and removes the managed copy.
        update_student(&mut vault, created.id, "Ada Lovelace", None, false).unwrap();
        let stored_cleared: Option<String> = vault
            .conn
            .query_row(
                "SELECT picture_path FROM students WHERE id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_cleared, None);
        assert!(!abs_v2.exists(), "cleared managed avatar must be removed");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn activity_cover_create_preserve_replace_clear_and_delete_lifecycle() {
        let root = scratch_dir("activity-cover-lifecycle");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let semester_id = vault.conn.last_insert_rowid();
        vault
            .conn
            .execute("INSERT INTO students (name, active) VALUES ('Ada', 1)", [])
            .unwrap();

        let ext = root.join("Downloads");
        fs::create_dir_all(&ext).unwrap();
        let cover_v1 = ext.join("trip-v1.png");
        let cover_v2 = ext.join("trip-v2.png");
        let cover_v3 = ext.join("trip-v3.png");
        fs::write(&cover_v1, b"cover-v1-bytes").unwrap();
        fs::write(&cover_v2, b"cover-v2-bytes").unwrap();
        fs::write(&cover_v3, b"cover-v3-bytes").unwrap();

        // 1. Create activity with cover.
        let activity_id = create_activity(
            &mut vault,
            "Science Fair",
            Some("Hall A"),
            Some(&cover_v1.to_string_lossy()),
            "2026-09-12",
            semester_id,
            None,
        )
        .unwrap();

        // Roster snapshot still populated.
        let roster_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM roster WHERE activity_id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(roster_count, 1);

        let stored_v1: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(stored_v1.starts_with(&format!("assets/covers/{activity_id}/")));
        assert!(!Path::new(&stored_v1).is_absolute());
        let abs_v1 = vault.resolve(&stored_v1);
        assert_eq!(fs::read(&abs_v1).unwrap(), b"cover-v1-bytes");
        assert!(cover_v1.is_file());

        // 2. Metadata-only edit passing back the resolved managed path preserves the file.
        update_activity(
            &mut vault,
            activity_id,
            "Science Fair 2026",
            Some("Main Hall"),
            Some(&abs_v1.to_string_lossy()),
            "2026-09-12",
            semester_id,
            None,
        )
        .unwrap();
        let stored_after_edit: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_after_edit, stored_v1);
        assert!(abs_v1.is_file());

        // 3. Replace cover copies new and cleans up previous managed copy.
        update_activity(
            &mut vault,
            activity_id,
            "Science Fair 2026",
            Some("Main Hall"),
            Some(&cover_v2.to_string_lossy()),
            "2026-09-12",
            semester_id,
            None,
        )
        .unwrap();
        let stored_v2: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(stored_v2, stored_v1);
        let abs_v2 = vault.resolve(&stored_v2);
        assert_eq!(fs::read(&abs_v2).unwrap(), b"cover-v2-bytes");
        assert!(!abs_v1.exists(), "superseded managed cover must be removed");

        // 4. Clear cover removes managed copy.
        update_activity(
            &mut vault,
            activity_id,
            "Science Fair 2026",
            None,
            None,
            "2026-09-12",
            semester_id,
            None,
        )
        .unwrap();
        let stored_cleared: Option<String> = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_cleared, None);
        assert!(!abs_v2.exists(), "cleared managed cover must be removed");

        // 5. Re-attach a cover, then delete the activity -> cover copy is cleaned up.
        update_activity(
            &mut vault,
            activity_id,
            "Science Fair 2026",
            None,
            Some(&cover_v3.to_string_lossy()),
            "2026-09-12",
            semester_id,
            None,
        )
        .unwrap();
        let stored_v3: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        let abs_v3 = vault.resolve(&stored_v3);
        assert!(abs_v3.is_file());

        delete_activity(&mut vault, activity_id).unwrap();
        assert!(
            !abs_v3.exists(),
            "deleting activity must clean up its managed cover copy"
        );
        assert!(cover_v3.is_file(), "external original must stay untouched");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn deleting_or_overwriting_external_originals_leaves_avatar_cover_and_enrolment_rendering_via_preview(
    ) {
        let root = scratch_dir("preview-resilience");
        let app_data = root.join("app-data");
        let preview_cache = app_data.join("previews");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let semester_id = vault.conn.last_insert_rowid();

        let ext = root.join("Downloads");
        fs::create_dir_all(&ext).unwrap();
        let ext_avatar = ext.join("avatar.jpg");
        let ext_cover = ext.join("cover.png");
        let ext_enrol = ext.join("enrol.webp");
        fs::write(&ext_avatar, b"original-avatar-jpeg").unwrap();
        fs::write(&ext_cover, b"original-cover-png").unwrap();
        fs::write(&ext_enrol, b"original-enrol-webp").unwrap();

        let student =
            create_student(&mut vault, "Ada", Some(&ext_avatar.to_string_lossy())).unwrap();
        let activity_id = create_activity(
            &mut vault,
            "Museum",
            None,
            Some(&ext_cover.to_string_lossy()),
            "2026-09-15",
            semester_id,
            None,
        )
        .unwrap();
        let face_id = crate::faces::store_enrolment_face(
            &vault.conn,
            &vault.root,
            student.id,
            (0.1, 0.1, 0.2, 0.2),
            0.95,
            &[1.0, 0.0],
            &ext_enrol,
        )
        .unwrap()
        .unwrap();

        // Replace one external original and delete the other two.
        fs::write(&ext_avatar, b"overwritten-external-bytes").unwrap();
        fs::remove_file(&ext_cover).unwrap();
        fs::remove_file(&ext_enrol).unwrap();

        // Verify all three stored vault-relative paths resolve and load cleanly via preview://.
        let avatar_stored: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM students WHERE id = ?1",
                params![student.id],
                |r| r.get(0),
            )
            .unwrap();
        let cover_stored: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        let enrol_stored: String = vault
            .conn
            .query_row(
                "SELECT source_path FROM faces WHERE id = ?1",
                params![face_id],
                |r| r.get(0),
            )
            .unwrap();

        for (stored, expected_bytes, expected_mime) in [
            (&avatar_stored, b"original-avatar-jpeg".as_slice(), "image/jpeg"),
            (&cover_stored, b"original-cover-png".as_slice(), "image/png"),
            (&enrol_stored, b"original-enrol-webp".as_slice(), "image/webp"),
        ] {
            let resolved_from_rel =
                crate::vault::resolve_preview_path(Some(&vault.root), stored).unwrap();
            let (bytes, mime) = crate::preview::load(&resolved_from_rel, &preview_cache).unwrap();
            assert_eq!(bytes, expected_bytes);
            assert_eq!(mime, expected_mime);

            // Also verify resolved absolute DTO path works through resolve_preview_path + load.
            let abs_str = resolved_from_rel.to_string_lossy().into_owned();
            let resolved_from_abs =
                crate::vault::resolve_preview_path(Some(&vault.root), &abs_str).unwrap();
            let (bytes2, mime2) = crate::preview::load(&resolved_from_abs, &preview_cache).unwrap();
            assert_eq!(bytes2, expected_bytes);
            assert_eq!(mime2, expected_mime);
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn update_activity_rolls_back_new_cover_when_report_guard_refuses_edit() {
        let root = scratch_dir("activity-cover-rollback");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let english: i64 = vault
            .conn
            .query_row("SELECT id FROM categories WHERE name = 'English'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let art: i64 = vault
            .conn
            .query_row("SELECT id FROM categories WHERE name = 'Art'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let student = create_student(&mut vault, "Ada", None).unwrap();

        let ext = root.join("Downloads");
        fs::create_dir_all(&ext).unwrap();
        let orig_cover = ext.join("orig.jpg");
        let new_cover = ext.join("new.jpg");
        fs::write(&orig_cover, b"orig-cover").unwrap();
        fs::write(&new_cover, b"new-cover").unwrap();

        let a1 = create_activity(
            &mut vault,
            "Essay",
            None,
            Some(&orig_cover.to_string_lossy()),
            "2026-09-10",
            sem,
            Some(english),
        )
        .unwrap();
        let a2 = create_activity(
            &mut vault,
            "Painting",
            None,
            None,
            "2026-09-11",
            sem,
            Some(art),
        )
        .unwrap();

        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/1/a.jpg')",
                params![a1],
            )
            .unwrap();
        let p1 = vault.conn.last_insert_rowid();
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/2/b.jpg')",
                params![a2],
            )
            .unwrap();
        let p2 = vault.conn.last_insert_rowid();
        reports::select(&vault.conn, student.id, p1, false).unwrap();
        reports::select(&vault.conn, student.id, p2, false).unwrap();

        let old_stored: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![a1],
                |r| r.get(0),
            )
            .unwrap();
        let old_abs = vault.resolve(&old_stored);

        // Changing a1's category to Art collides with a2 in Ada's report -> must fail.
        let err = update_activity(
            &mut vault,
            a1,
            "Essay",
            None,
            Some(&new_cover.to_string_lossy()),
            "2026-09-10",
            sem,
            Some(art),
        )
        .err()
        .unwrap();
        assert!(!err.is_empty());

        // Old managed cover is still intact and no orphaned new cover remains in assets/covers/<a1>.
        assert!(old_abs.is_file());
        let cover_dirs: Vec<_> = fs::read_dir(vault.root.join(format!("assets/covers/{a1}")))
            .unwrap()
            .collect();
        assert_eq!(cover_dirs.len(), 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn delete_activity_moves_all_photos_to_unassigned_clearing_tags_faces_and_reports_without_deleting_photo_files() {
        let root = scratch_dir("delete-activity-safe");
        let mut vault = init_new_vault(&root.join("app-data"), &root.join("Vault")).unwrap();

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let english: i64 = vault
            .conn
            .query_row("SELECT id FROM categories WHERE name = 'English'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let ada = create_student(&mut vault, "Ada", None).unwrap();

        let ext = root.join("Downloads");
        fs::create_dir_all(&ext).unwrap();
        let cover_src = ext.join("cover.jpg");
        fs::write(&cover_src, b"cover-bytes").unwrap();

        let activity_id = create_activity(
            &mut vault,
            "Poetry",
            None,
            Some(&cover_src.to_string_lossy()),
            "2026-09-10",
            sem,
            Some(english),
        )
        .unwrap();
        let cover_stored: String = vault
            .conn
            .query_row(
                "SELECT picture_path FROM activities WHERE id = ?1",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        let cover_abs = vault.resolve(&cover_stored);
        assert!(cover_abs.is_file());

        // Add two managed photos to the activity, with tags, faces, face_state, and a Report selection.
        let mut photo_files = Vec::new();
        let mut photo_ids = Vec::new();
        for idx in 1..=2 {
            vault
                .conn
                .execute(
                    "INSERT INTO photos (activity_id, path, face_state, unreadable_reason, analysed_model)
                     VALUES (?1, ?2, 'analysed', 'stale', ?3)",
                    params![activity_id, format!("pending-{idx}"), crate::faces::MODEL_ID],
                )
                .unwrap();
            let pid = vault.conn.last_insert_rowid();
            let rel = format!("assets/photos/{pid}/shot-{idx}.jpg");
            let abs = vault.resolve(&rel);
            fs::create_dir_all(abs.parent().unwrap()).unwrap();
            fs::write(&abs, format!("shot-bytes-{idx}")).unwrap();
            vault
                .conn
                .execute("UPDATE photos SET path = ?1 WHERE id = ?2", params![&rel, pid])
                .unwrap();
            vault
                .conn
                .execute(
                    "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score, matched_student_id, model)
                     VALUES (?1, NULL, 0.1, 0.1, 0.2, 0.2, 0.9, ?2, ?3)",
                    params![pid, ada.id, crate::faces::MODEL_ID],
                )
                .unwrap();
            let fid = vault.conn.last_insert_rowid();
            vault
                .conn
                .execute(
                    "INSERT INTO photo_tags (photo_id, student_id, face_id, source) VALUES (?1, ?2, ?3, ?4)",
                    params![pid, ada.id, fid, crate::faces::FACE_CHIP],
                )
                .unwrap();
            photo_ids.push(pid);
            photo_files.push((rel, abs));
        }

        reports::select(&vault.conn, ada.id, photo_ids[0], false).unwrap();
        reports::set_done(&vault.conn, ada.id, sem, true).unwrap();

        delete_activity(&mut vault, activity_id).unwrap();

        // Activity row deleted and managed cover cleaned up.
        let act_exists: bool = vault
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
                params![activity_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!act_exists);
        assert!(!cover_abs.exists());

        // Every activity photo stays in DB as Unassigned with clean tags/faces/state and intact file on disk.
        for (idx, (&pid, (rel, abs))) in photo_ids.iter().zip(photo_files.iter()).enumerate() {
            assert!(abs.is_file(), "photo file must not be deleted or trashed");
            assert_eq!(
                fs::read(abs).unwrap(),
                format!("shot-bytes-{}", idx + 1).into_bytes()
            );
            let (act_id, stored, face_state, unreadable, model): (
                Option<i64>,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
            ) = vault
                .conn
                .query_row(
                    "SELECT activity_id, path, face_state, unreadable_reason, analysed_model FROM photos WHERE id = ?1",
                    params![pid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .unwrap();
            assert_eq!(act_id, None);
            assert_eq!(&stored, rel);
            assert_eq!(face_state, None);
            assert_eq!(unreadable, None);
            assert_eq!(model, None);

            let tags: i64 = vault
                .conn
                .query_row("SELECT COUNT(*) FROM photo_tags WHERE photo_id = ?1", params![pid], |r| r.get(0))
                .unwrap();
            let faces_left: i64 = vault
                .conn
                .query_row("SELECT COUNT(*) FROM faces WHERE photo_id = ?1", params![pid], |r| r.get(0))
                .unwrap();
            let sels: i64 = vault
                .conn
                .query_row("SELECT COUNT(*) FROM report_selections WHERE photo_id = ?1", params![pid], |r| r.get(0))
                .unwrap();
            assert_eq!(tags, 0);
            assert_eq!(faces_left, 0);
            assert_eq!(sels, 0);
        }

        // Report Done cleared and notice recorded.
        assert!(!reports::state(&vault.conn, ada.id, sem).unwrap().done);
        let notices = reports::notices(&vault.conn).unwrap();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("Ada"), "{}", notices[0]);

        fs::remove_dir_all(&root).unwrap();
    }
}
