use crate::models::UnassignedPhoto;
use crate::reports;
use crate::vault::{OpenedVault, TrashAdapter, ASSETS_DIR_NAME};
use rusqlite::{params, OptionalExtension};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Lists all managed photos in the Unassigned pool (`activity_id IS NULL`),
/// newest first (`id DESC`), resolving vault-relative paths and flagging
/// any missing files cleanly (`exists = false`).
pub fn list_unassigned_photos(vault: &OpenedVault) -> Result<Vec<UnassignedPhoto>, String> {
    let mut stmt = vault
        .conn
        .prepare(
            "SELECT id, path FROM photos
             WHERE activity_id IS NULL
             ORDER BY id DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let stored: String = row.get(1)?;
            let resolved = vault.resolve(&stored);
            let path = resolved.to_string_lossy().into_owned();
            let file_name = resolved
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            Ok(UnassignedPhoto {
                id,
                exists: resolved.is_file(),
                file_name,
                path,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())
}

/// Assigns Unassigned photos (`activity_id IS NULL`) to `activity_id` in place
/// without moving files on disk, and adjusts the destination activity's
/// `face_jobs` cursor so newly assigned photos are picked up by its Analysis job
/// (ADR 0006).
pub fn assign_photos_to_activity(
    vault: &mut OpenedVault,
    photo_ids: &[i64],
    activity_id: i64,
) -> Result<usize, String> {
    let activity_exists: bool = vault
        .conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !activity_exists {
        return Err("That activity no longer exists.".to_string());
    }

    let mut seen = HashSet::new();
    let unique_ids: Vec<i64> = photo_ids
        .iter()
        .copied()
        .filter(|id| seen.insert(*id))
        .collect();
    if unique_ids.is_empty() {
        return Ok(0);
    }

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let mut assigned = 0usize;
    let mut min_assigned_id: Option<i64> = None;

    for photo_id in unique_ids {
        let updated = tx
            .execute(
                "UPDATE photos
                 SET activity_id = ?1,
                     face_state = NULL,
                     unreadable_reason = NULL,
                     analysed_model = NULL
                 WHERE id = ?2 AND activity_id IS NULL",
                params![activity_id, photo_id],
            )
            .map_err(|error| error.to_string())?;
        if updated > 0 {
            assigned += updated;
            min_assigned_id = Some(match min_assigned_id {
                Some(current) => current.min(photo_id),
                None => photo_id,
            });
        }
    }

    if let Some(min_id) = min_assigned_id {
        let job: Option<(String, i64)> = tx
            .query_row(
                "SELECT status, cursor_photo_id FROM face_jobs WHERE activity_id = ?1",
                params![activity_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some((status, cursor_photo_id)) = job {
            let next_cursor = if cursor_photo_id >= min_id {
                (min_id - 1).max(0)
            } else {
                cursor_photo_id
            };
            let next_status = if status == "done" { "idle" } else { status.as_str() };
            if next_cursor != cursor_photo_id || next_status != status {
                tx.execute(
                    "UPDATE face_jobs
                     SET cursor_photo_id = ?2,
                         status = ?3,
                         updated_at = datetime('now')
                     WHERE activity_id = ?1",
                    params![activity_id, next_cursor, next_status],
                )
                .map_err(|error| error.to_string())?;
            }
        }
    }

    tx.commit().map_err(|error| error.to_string())?;
    Ok(assigned)
}

/// Moves managed photo files to OS Trash via `TrashAdapter`, removes their
/// database rows (clearing any Report selections with notice), and prunes
/// emptied ID-scoped photo folders inside `assets/photos/`.
pub fn trash_photos(
    vault: &mut OpenedVault,
    photo_ids: &[i64],
    trash: &dyn TrashAdapter,
) -> Result<usize, String> {
    let mut seen = HashSet::new();
    let unique_ids: Vec<i64> = photo_ids
        .iter()
        .copied()
        .filter(|id| seen.insert(*id))
        .collect();
    if unique_ids.is_empty() {
        return Ok(0);
    }

    let mut targets: Vec<(i64, String, PathBuf)> = Vec::new();
    for photo_id in unique_ids {
        let stored: Option<String> = vault
            .conn
            .query_row(
                "SELECT path FROM photos WHERE id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(stored) = stored {
            let resolved = vault.resolve(&stored);
            targets.push((photo_id, stored, resolved));
        }
    }

    if targets.is_empty() {
        return Ok(0);
    }

    let photos_root = vault.root.join(ASSETS_DIR_NAME).join("photos");
    let mut trashed_ids: Vec<i64> = Vec::with_capacity(targets.len());

    for (photo_id, stored, resolved) in &targets {
        let is_managed = !Path::new(stored).is_absolute() && resolved.starts_with(&vault.root);
        if is_managed && resolved.exists() {
            trash.trash(resolved)?;
            prune_empty_photo_dir(resolved.parent(), &photos_root);
        }
        trashed_ids.push(*photo_id);
    }

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;
    reports::forget_photos(&tx, &trashed_ids)?;
    for photo_id in &trashed_ids {
        tx.execute("DELETE FROM photos WHERE id = ?1", params![photo_id])
            .map_err(|error| error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())?;

    Ok(trashed_ids.len())
}

fn prune_empty_photo_dir(dir: Option<&Path>, photos_root: &Path) {
    let Some(dir) = dir else {
        return;
    };
    if dir == photos_root || !dir.starts_with(photos_root) {
        return;
    }
    let _ = fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::vault::init_new_vault;
    use rusqlite::params;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "checklist-unassigned-{}-{id}-{label}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn open_test_vault(label: &str) -> (TestDir, OpenedVault) {
        let dir = TestDir::new(label);
        let app_data = dir.0.join("app-data");
        let vault_dir = dir.0.join("vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();
        (dir, vault)
    }

    fn insert_managed_photo(
        vault: &OpenedVault,
        activity_id: Option<i64>,
        file_name: &str,
        write_file: bool,
    ) -> (i64, PathBuf) {
        let placeholder = format!(
            "__pending__/{file_name}/{}",
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![activity_id, placeholder],
            )
            .unwrap();
        let photo_id = vault.conn.last_insert_rowid();
        let rel = format!("assets/photos/{photo_id}/{file_name}");
        vault
            .conn
            .execute(
                "UPDATE photos SET path = ?1 WHERE id = ?2",
                params![rel, photo_id],
            )
            .unwrap();
        let abs = vault.resolve(&rel);
        if write_file {
            fs::create_dir_all(abs.parent().unwrap()).unwrap();
            fs::write(&abs, format!("bytes-{photo_id}")).unwrap();
        }
        (photo_id, abs)
    }

    fn create_test_activity(vault: &OpenedVault, name: &str) -> i64 {
        vault
            .conn
            .execute(
                "INSERT OR IGNORE INTO semesters (name) VALUES ('Spring 2026')",
                [],
            )
            .unwrap();
        let sem_id: i64 = vault
            .conn
            .query_row(
                "SELECT id FROM semesters WHERE name = 'Spring 2026'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        db::create_activity(&vault.conn, name, None, None, "2026-05-01", sem_id, None).unwrap()
    }

    #[test]
    fn list_unassigned_photos_returns_only_null_activity_photos_and_flags_missing_files() {
        let (_dir, vault) = open_test_vault("list");
        let activity_id = create_test_activity(&vault, "Sports Day");

        let (_assigned_id, _) = insert_managed_photo(&vault, Some(activity_id), "assigned.jpg", true);
        let (present_id, present_abs) = insert_managed_photo(&vault, None, "present.jpg", true);
        let (missing_id, missing_abs) = insert_managed_photo(&vault, None, "missing.jpg", false);

        let photos = list_unassigned_photos(&vault).unwrap();
        assert_eq!(photos.len(), 2);

        // Newest first (id DESC).
        assert_eq!(photos[0].id, missing_id);
        assert_eq!(photos[0].file_name, "missing.jpg");
        assert_eq!(photos[0].path, missing_abs.to_string_lossy());
        assert!(!photos[0].exists);

        assert_eq!(photos[1].id, present_id);
        assert_eq!(photos[1].file_name, "present.jpg");
        assert_eq!(photos[1].path, present_abs.to_string_lossy());
        assert!(photos[1].exists);
    }

    #[test]
    fn assign_photos_to_activity_updates_in_place_without_moving_files_and_rewinds_face_job_cursor()
    {
        let (_dir, mut vault) = open_test_vault("assign");
        let activity_id = create_test_activity(&vault, "Field Trip");

        // Insert Unassigned photo first so its id is LOWER than the activity's existing photo.
        let (unassigned_id, unassigned_abs) =
            insert_managed_photo(&vault, None, "early.jpg", true);
        let original_stored: String = vault
            .conn
            .query_row(
                "SELECT path FROM photos WHERE id = ?1",
                params![unassigned_id],
                |row| row.get(0),
            )
            .unwrap();

        let (existing_id, _) =
            insert_managed_photo(&vault, Some(activity_id), "later.jpg", true);
        assert!(unassigned_id < existing_id);

        // Simulate a finished Analysis job whose cursor already passed unassigned_id.
        db::ensure_face_job(&vault.conn, activity_id).unwrap();
        vault
            .conn
            .execute(
                "UPDATE face_jobs SET status = 'done', cursor_photo_id = ?2 WHERE activity_id = ?1",
                params![activity_id, existing_id],
            )
            .unwrap();

        // Rejects nonexistent activity without mutating anything.
        let err = assign_photos_to_activity(&mut vault, &[unassigned_id], 999_999)
            .err()
            .unwrap();
        assert!(err.contains("no longer exists"));
        assert_eq!(list_unassigned_photos(&vault).unwrap().len(), 1);

        // Assigns cleanly in place.
        let assigned =
            assign_photos_to_activity(&mut vault, &[unassigned_id, unassigned_id], activity_id)
                .unwrap();
        assert_eq!(assigned, 1);
        assert!(list_unassigned_photos(&vault).unwrap().is_empty());

        // Zero-move: stored path and file on disk are completely untouched.
        let (new_activity_id, new_stored): (Option<i64>, String) = vault
            .conn
            .query_row(
                "SELECT activity_id, path FROM photos WHERE id = ?1",
                params![unassigned_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(new_activity_id, Some(activity_id));
        assert_eq!(new_stored, original_stored);
        assert!(unassigned_abs.is_file());
        assert_eq!(
            fs::read(&unassigned_abs).unwrap(),
            format!("bytes-{unassigned_id}").into_bytes()
        );

        // ADR 0006: destination activity's Analysis job sees unanalysed work and worker picks up unassigned_id.
        let job = crate::faces::load_job(&vault.conn, activity_id).unwrap();
        assert_eq!(job.total, 2);
        assert!(job.analysed < job.total);
        assert_ne!(job.status, "done");

        let next_photo_id: Option<i64> = vault
            .conn
            .query_row(
                "SELECT p.id FROM photos p
                 JOIN face_jobs j ON j.activity_id = p.activity_id
                 WHERE p.activity_id = ?1 AND p.id > j.cursor_photo_id
                 ORDER BY p.id ASC LIMIT 1",
                params![activity_id],
                |row| row.get(0),
            )
            .ok();
        assert_eq!(next_photo_id, Some(unassigned_id));
    }

    #[test]
    fn trash_photos_uses_trash_adapter_deletes_rows_prunes_empty_asset_dir_and_tolerates_missing_files(
    ) {
        let (_dir, mut vault) = open_test_vault("trash");
        let (present_id, present_abs) = insert_managed_photo(&vault, None, "keep-me-not.jpg", true);
        let (missing_id, _missing_abs) = insert_managed_photo(&vault, None, "already-gone.jpg", false);
        let (survivor_id, survivor_abs) = insert_managed_photo(&vault, None, "survivor.jpg", true);

        let trash = crate::vault::tests::FakeTrashAdapter::new();
        let trashed = trash_photos(&mut vault, &[present_id, missing_id], &trash).unwrap();
        assert_eq!(trashed, 2);

        // Present file went through TrashAdapter and its empty ID folder was pruned.
        assert_eq!(trash.paths(), vec![present_abs.clone()]);
        assert!(!present_abs.exists());
        assert!(!present_abs.parent().unwrap().exists());

        // `assets/photos/` and surviving photo remain intact.
        assert!(vault.root.join("assets").join("photos").is_dir());
        assert!(survivor_abs.is_file());

        let remaining = list_unassigned_photos(&vault).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, survivor_id);
    }

    #[test]
    fn export_photos_copies_unassigned_managed_photos_and_reports_missing_ones() {
        let (dir, vault) = open_test_vault("export-unassigned");
        let (present_id, _) = insert_managed_photo(&vault, None, "sunset.jpg", true);
        let (missing_id, _) = insert_managed_photo(&vault, None, "missing.jpg", false);

        let dest = dir.0.join("exported");
        fs::create_dir_all(&dest).unwrap();

        let outcome = crate::commands::photos::export_photos_in_vault(
            &vault,
            vec![present_id, missing_id, present_id],
            &dest,
        )
        .unwrap();

        assert_eq!(outcome.copied, 1);
        assert_eq!(outcome.missing, vec!["missing.jpg".to_string()]);
        assert_eq!(
            fs::read(dest.join("sunset.jpg")).unwrap(),
            format!("bytes-{present_id}").into_bytes()
        );
    }

    #[test]
    fn unassigned_photos_reject_student_tagging_and_report_selection() {
        let (_dir, vault) = open_test_vault("guards");
        vault
            .conn
            .execute("INSERT INTO students (name) VALUES ('Ada')", [])
            .unwrap();
        let student_id = vault.conn.last_insert_rowid();
        let (unassigned_id, _) = insert_managed_photo(&vault, None, "unassigned.jpg", true);

        let tag_err = crate::commands::photos::set_photo_tags_in_conn(
            &vault.conn,
            unassigned_id,
            vec![student_id],
        )
        .err()
        .unwrap();
        assert!(tag_err.contains("Unassigned photos cannot be tagged"));

        let tag_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM photo_tags WHERE photo_id = ?1",
                params![unassigned_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tag_count, 0);

        let report_err = reports::select(&vault.conn, student_id, unassigned_id, false)
            .err()
            .unwrap();
        assert_eq!(report_err, reports::ReportRefusal::PhotoGone);

        let report_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM report_selections WHERE photo_id = ?1",
                params![unassigned_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(report_count, 0);
    }
}
