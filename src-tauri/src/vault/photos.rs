use crate::faces::{BACKFILL, FACE_CHIP, REVIEW_QUEUE, WAS_FACE};
use crate::reports;
use crate::vault::{
    is_managed_asset_path, prune_empty_ancestors, OpenedVault, TrashAdapter, ASSETS_DIR_NAME,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn dedup_ids(photo_ids: &[i64]) -> Vec<i64> {
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(photo_ids.len());
    for &id in photo_ids {
        if seen.insert(id) {
            unique.push(id);
        }
    }
    unique
}

pub(crate) fn ensure_activity_exists(conn: &Connection, activity_id: i64) -> Result<(), String> {
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !exists {
        return Err("That activity no longer exists.".to_string());
    }
    Ok(())
}

/// Ensures the destination activity's Analysis job cursor is rewound before
/// `min_photo_id` and re-armed from `done` -> `idle` so newly moved/assigned
/// photos are never skipped (ADR 0006).
pub(crate) fn rewind_face_job_cursor(
    tx: &rusqlite::Transaction<'_>,
    activity_id: i64,
    min_photo_id: i64,
) -> Result<(), String> {
    let rewind_cursor = min_photo_id.saturating_sub(1);
    tx.execute(
        "UPDATE face_jobs
         SET cursor_photo_id = MIN(cursor_photo_id, ?2),
             status = CASE WHEN status = 'done' THEN 'idle' ELSE status END,
             updated_at = datetime('now')
         WHERE activity_id = ?1",
        params![activity_id, rewind_cursor],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

/// Moves one or more photos into `target_activity_id` without moving files on disk.
///
/// Clears Report selections (clearing Done and recording a report notice), keeps
/// `photo_tags` for students present on the destination Roster while dropping
/// tags for students absent from it, demotes kept face-bound tags to
/// `was a face tag`, deletes activity-scoped `faces`, resets face analysis
/// columns, leaves manual Coverage counts untouched on both activities, and
/// adjusts the destination activity's `face_jobs` cursor so the Analysis job
/// picks up the moved photos.
pub fn move_photos_to_activity(
    vault: &mut OpenedVault,
    photo_ids: &[i64],
    target_activity_id: i64,
) -> Result<usize, String> {
    ensure_activity_exists(&vault.conn, target_activity_id)?;

    let unique_ids = dedup_ids(photo_ids);
    if unique_ids.is_empty() {
        return Ok(0);
    }

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let mut movable_ids = Vec::new();
    for id in unique_ids {
        let current_activity: Option<Option<i64>> = tx
            .query_row(
                "SELECT activity_id FROM photos WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(current_activity) = current_activity {
            if current_activity != Some(target_activity_id) {
                movable_ids.push(id);
            }
        }
    }

    if movable_ids.is_empty() {
        tx.commit().map_err(|error| error.to_string())?;
        return Ok(0);
    }

    // Fire report notices and clear Done while photos still point to their source activity.
    reports::forget_photos(&tx, &movable_ids)?;

    for &photo_id in &movable_ids {
        tx.execute(
            "DELETE FROM report_selections WHERE photo_id = ?1",
            params![photo_id],
        )
        .map_err(|error| error.to_string())?;

        // Keep tags for students on the destination Roster; drop all others.
        tx.execute(
            "DELETE FROM photo_tags
             WHERE photo_id = ?1
               AND student_id NOT IN (
                   SELECT student_id FROM roster WHERE activity_id = ?2
               )",
            params![photo_id, target_activity_id],
        )
        .map_err(|error| error.to_string())?;

        // Demote kept face-bound tags before deleting activity-scoped faces.
        tx.execute(
            "UPDATE photo_tags
             SET face_id = NULL, source = ?2
             WHERE photo_id = ?1
               AND (face_id IS NOT NULL OR source IN (?3, ?4, ?5))",
            params![photo_id, WAS_FACE, FACE_CHIP, REVIEW_QUEUE, BACKFILL],
        )
        .map_err(|error| error.to_string())?;

        tx.execute("DELETE FROM faces WHERE photo_id = ?1", params![photo_id])
            .map_err(|error| error.to_string())?;

        tx.execute(
            "UPDATE photos
             SET activity_id = ?2,
                 face_state = NULL,
                 unreadable_reason = NULL,
                 analysed_model = NULL
             WHERE id = ?1",
            params![photo_id, target_activity_id],
        )
        .map_err(|error| error.to_string())?;
    }

    // Ensure destination Analysis job does not skip moved photos whose IDs are <= cursor_photo_id.
    if let Some(min_moved_id) = movable_ids.iter().copied().min() {
        rewind_face_job_cursor(&tx, target_activity_id, min_moved_id)?;
    }

    tx.commit().map_err(|error| error.to_string())?;
    Ok(movable_ids.len())
}

pub(crate) fn unassign_photos_in_tx(
    tx: &rusqlite::Transaction<'_>,
    photo_ids: &[i64],
) -> Result<(), String> {
    if photo_ids.is_empty() {
        return Ok(());
    }
    reports::forget_photos(tx, photo_ids)?;
    for &photo_id in photo_ids {
        tx.execute(
            "DELETE FROM report_selections WHERE photo_id = ?1",
            params![photo_id],
        )
        .map_err(|error| error.to_string())?;
        tx.execute(
            "DELETE FROM photo_tags WHERE photo_id = ?1",
            params![photo_id],
        )
        .map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM faces WHERE photo_id = ?1", params![photo_id])
            .map_err(|error| error.to_string())?;
        tx.execute(
            "UPDATE photos
             SET activity_id = NULL,
                 face_state = NULL,
                 unreadable_reason = NULL,
                 analysed_model = NULL
             WHERE id = ?1",
            params![photo_id],
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Moves one or more photos from their activity to Unassigned (`activity_id = NULL`)
/// without moving files on disk.
///
/// Clears Report selections (with report notice and Done reset), deletes `photo_tags`
/// and `faces`, resets face analysis columns, and leaves manual Coverage untouched.
pub fn move_photos_to_unassigned(
    vault: &mut OpenedVault,
    photo_ids: &[i64],
) -> Result<usize, String> {
    let unique_ids = dedup_ids(photo_ids);
    if unique_ids.is_empty() {
        return Ok(0);
    }

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let mut assigned_ids = Vec::new();
    for id in unique_ids {
        let activity_id: Option<Option<i64>> = tx
            .query_row(
                "SELECT activity_id FROM photos WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if matches!(activity_id, Some(Some(_))) {
            assigned_ids.push(id);
        }
    }

    if assigned_ids.is_empty() {
        tx.commit().map_err(|error| error.to_string())?;
        return Ok(0);
    }

    unassign_photos_in_tx(&tx, &assigned_ids)?;
    tx.commit().map_err(|error| error.to_string())?;
    Ok(assigned_ids.len())
}

pub fn is_managed_photo_path(stored: &str) -> bool {
    is_managed_asset_path(stored, &["photos"])
}

pub struct TrashTarget {
    pub photo_id: i64,
    pub managed_abs: Option<PathBuf>,
}

/// Resolves the database rows to trash so callers can perform OS Trash I/O
/// outside the SQLite connection lock.
pub fn collect_trash_targets(
    conn: &Connection,
    vault_root: &Path,
    photo_ids: &[i64],
) -> Result<Vec<TrashTarget>, String> {
    let unique_ids = dedup_ids(photo_ids);
    let mut targets = Vec::with_capacity(unique_ids.len());
    for photo_id in unique_ids {
        let stored: Option<String> = conn
            .query_row(
                "SELECT path FROM photos WHERE id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(stored) = stored {
            let managed_abs = if is_managed_photo_path(&stored) {
                Some(vault_root.join(&stored))
            } else {
                None
            };
            targets.push(TrashTarget {
                photo_id,
                managed_abs,
            });
        }
    }
    Ok(targets)
}

/// Executes OS Trash calls for `targets` and prunes emptied ID-scoped folders.
/// Returns `(trashed_ids, first_error)` so the caller can delete DB rows for
/// every item already trashed before propagating any mid-batch error.
pub fn trash_target_files(
    vault_root: &Path,
    targets: &[TrashTarget],
    trash: &dyn TrashAdapter,
) -> (Vec<i64>, Option<String>) {
    let photos_root = vault_root.join(ASSETS_DIR_NAME).join("photos");
    let mut trashed_ids = Vec::with_capacity(targets.len());
    for target in targets {
        if let Some(ref abs) = target.managed_abs {
            if abs.exists() {
                if let Err(error) = trash.trash(abs) {
                    return (trashed_ids, Some(error));
                }
                prune_empty_ancestors(abs.parent(), &photos_root);
            }
        }
        trashed_ids.push(target.photo_id);
    }
    (trashed_ids, None)
}

/// Deletes database rows (and records Report notices / Done resets) for all
/// `photo_ids` whose files have been trashed.
pub fn delete_trashed_photo_rows(conn: &mut Connection, photo_ids: &[i64]) -> Result<(), String> {
    if photo_ids.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction().map_err(|error| error.to_string())?;
    reports::forget_photos(&tx, photo_ids)?;
    for &photo_id in photo_ids {
        tx.execute("DELETE FROM photos WHERE id = ?1", params![photo_id])
            .map_err(|error| error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())
}

/// Moves one or more photos' managed files to OS Trash via `TrashAdapter`,
/// removes their database rows (clearing any Report selections with notice),
/// and prunes emptied ID-scoped photo folders inside `assets/photos/`.
///
/// If a mid-batch Trash call fails, database rows for any items already moved
/// to Trash are still deleted so SQLite never retains ghost rows.
#[cfg(test)]
pub fn trash_photos(
    vault: &mut OpenedVault,
    photo_ids: &[i64],
    trash: &dyn TrashAdapter,
) -> Result<usize, String> {
    let targets = collect_trash_targets(&vault.conn, &vault.root, photo_ids)?;
    if targets.is_empty() {
        return Ok(0);
    }
    let (trashed_ids, trash_err) = trash_target_files(&vault.root, &targets, trash);
    delete_trashed_photo_rows(&mut vault.conn, &trashed_ids)?;
    if let Some(error) = trash_err {
        return Err(error);
    }
    Ok(trashed_ids.len())
}

/// Moves a single photo's managed file to OS Trash via `TrashAdapter`, removes
/// its database row, and fires any Report notice / Done reset.
#[cfg(test)]
pub fn trash_photo(
    vault: &mut OpenedVault,
    photo_id: i64,
    trash: &dyn TrashAdapter,
) -> Result<(), String> {
    trash_photos(vault, &[photo_id], trash).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::faces;
    use crate::vault::init_new_vault;
    use crate::vault::tests::FakeTrashAdapter;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-vault-photos-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn setup_vault(label: &str) -> (PathBuf, OpenedVault, i64, i64) {
        let root = scratch_dir(label);
        let vault = init_new_vault(&root.join("app-data"), &root.join("Vault")).unwrap();
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let semester_id = vault.conn.last_insert_rowid();
        let english_id: i64 = vault
            .conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'English'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        (root, vault, semester_id, english_id)
    }

    fn add_student(vault: &OpenedVault, name: &str) -> i64 {
        vault
            .conn
            .execute(
                "INSERT INTO students (name, active, face_consent) VALUES (?1, 1, 1)",
                params![name],
            )
            .unwrap();
        vault.conn.last_insert_rowid()
    }

    fn add_managed_photo(vault: &OpenedVault, activity_id: Option<i64>, file_name: &str) -> (i64, String, PathBuf) {
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path, face_state, unreadable_reason, analysed_model)
                 VALUES (?1, 'pending', 'analysed', 'old reason', ?2)",
                params![activity_id, faces::MODEL_ID],
            )
            .unwrap();
        let photo_id = vault.conn.last_insert_rowid();
        let rel = format!("{ASSETS_DIR_NAME}/photos/{photo_id}/{file_name}");
        let abs = vault.resolve(&rel);
        fs::create_dir_all(abs.parent().unwrap()).unwrap();
        fs::write(&abs, format!("photo-bytes-{photo_id}")).unwrap();
        vault
            .conn
            .execute("UPDATE photos SET path = ?1 WHERE id = ?2", params![&rel, photo_id])
            .unwrap();
        (photo_id, rel, abs)
    }

    fn add_face(vault: &OpenedVault, photo_id: i64, matched_student_id: Option<i64>) -> i64 {
        vault
            .conn
            .execute(
                "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score, matched_student_id, model)
                 VALUES (?1, NULL, 0.1, 0.1, 0.2, 0.2, 0.95, ?2, ?3)",
                params![photo_id, matched_student_id, faces::MODEL_ID],
            )
            .unwrap();
        vault.conn.last_insert_rowid()
    }

    #[test]
    fn move_photos_to_activity_updates_db_in_place_prunes_non_roster_tags_demotes_face_tags_clears_reports_and_rewinds_face_job() {
        let (root, mut vault, semester_id, english_id) = setup_vault("move-to-activity");
        let ada = add_student(&vault, "Ada");
        let grace = add_student(&vault, "Grace");
        let linus = add_student(&vault, "Linus");

        let act_a = db::create_activity(
            &vault.conn,
            "Activity A",
            None,
            None,
            "2026-09-01",
            semester_id,
            Some(english_id),
        )
        .unwrap();
        let act_b = db::create_activity(
            &vault.conn,
            "Activity B",
            None,
            None,
            "2026-09-02",
            semester_id,
            Some(english_id),
        )
        .unwrap();

        // Destination roster has Ada and Linus, NOT Grace.
        db::set_roster(&vault.conn, act_b, &[ada, linus]).unwrap();
        // Set manual Coverage counts on both activities; they must remain untouched.
        db::set_photo_count(&vault.conn, act_a, ada, 4).unwrap();
        db::set_photo_count(&vault.conn, act_a, grace, 2).unwrap();
        db::set_photo_count(&vault.conn, act_b, ada, 1).unwrap();
        db::set_photo_count(&vault.conn, act_b, linus, 3).unwrap();

        // Create moved photo first so its ID is lower than a later photo in Activity B.
        let (moved_id, moved_rel, moved_abs) = add_managed_photo(&vault, Some(act_a), "shared.jpg");
        let (b_existing_id, _, _) = add_managed_photo(&vault, Some(act_b), "existing-b.jpg");
        assert!(moved_id < b_existing_id);

        // Activity B's Analysis job finished at b_existing_id (> moved_id).
        db::ensure_face_job(&vault.conn, act_b).unwrap();
        vault
            .conn
            .execute(
                "UPDATE face_jobs SET status = 'done', cursor_photo_id = ?2 WHERE activity_id = ?1",
                params![act_b, b_existing_id],
            )
            .unwrap();

        // Attach faces & tags on the moved photo:
        // - Ada: face-bound tag (on destination Roster -> kept and demoted to WAS_FACE)
        // - Linus: manual tag (on destination Roster -> kept as 'manual')
        // - Grace: face-bound tag (NOT on destination Roster -> dropped)
        let ada_face = add_face(&vault, moved_id, Some(ada));
        let grace_face = add_face(&vault, moved_id, Some(grace));
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, face_id, source) VALUES (?1, ?2, ?3, ?4)",
                params![moved_id, ada, ada_face, FACE_CHIP],
            )
            .unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, face_id, source) VALUES (?1, ?2, NULL, 'manual')",
                params![moved_id, linus],
            )
            .unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, face_id, source) VALUES (?1, ?2, ?3, ?4)",
                params![moved_id, grace, grace_face, REVIEW_QUEUE],
            )
            .unwrap();

        // Select moved_id for Ada's report and mark Ada Done.
        reports::select(&vault.conn, ada, moved_id, false).unwrap();
        reports::set_done(&vault.conn, ada, semester_id, true).unwrap();

        let moved_count = move_photos_to_activity(&mut vault, &[moved_id], act_b).unwrap();
        assert_eq!(moved_count, 1);

        // 1. File untouched on disk, stored path unchanged, activity_id updated, face columns cleared.
        assert!(moved_abs.is_file());
        assert_eq!(fs::read(&moved_abs).unwrap(), format!("photo-bytes-{moved_id}").into_bytes());
        let (activity_id, stored_path, face_state, unreadable, model): (
            Option<i64>,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = vault
            .conn
            .query_row(
                "SELECT activity_id, path, face_state, unreadable_reason, analysed_model FROM photos WHERE id = ?1",
                params![moved_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .unwrap();
        assert_eq!(activity_id, Some(act_b));
        assert_eq!(stored_path, moved_rel);
        assert_eq!(face_state, None);
        assert_eq!(unreadable, None);
        assert_eq!(model, None);

        // 2. Report selections cleared, Done cleared, notice recorded.
        let sel_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM report_selections WHERE photo_id = ?1",
                params![moved_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(sel_count, 0);
        assert!(!reports::state(&vault.conn, ada, semester_id).unwrap().done);
        let notices = reports::notices(&vault.conn).unwrap();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("Ada"), "{}", notices[0]);

        // 3. Tags: Ada kept & demoted to WAS_FACE with face_id = NULL; Linus kept as 'manual'; Grace dropped.
        let tags: Vec<(i64, Option<i64>, String)> = vault
            .conn
            .prepare("SELECT student_id, face_id, source FROM photo_tags WHERE photo_id = ?1 ORDER BY student_id")
            .unwrap()
            .query_map(params![moved_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            tags,
            vec![
                (ada, None, WAS_FACE.to_string()),
                (linus, None, "manual".to_string()),
            ]
        );

        // 4. Activity-scoped faces deleted for the moved photo.
        let face_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM faces WHERE photo_id = ?1",
                params![moved_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(face_count, 0);

        // 5. Manual Coverage counts unchanged on both activities.
        let count_for = |act: i64, stu: i64| -> i64 {
            vault
                .conn
                .query_row(
                    "SELECT photo_count FROM roster WHERE activity_id = ?1 AND student_id = ?2",
                    params![act, stu],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(count_for(act_a, ada), 4);
        assert_eq!(count_for(act_a, grace), 2);
        assert_eq!(count_for(act_b, ada), 1);
        assert_eq!(count_for(act_b, linus), 3);

        // 6. Destination Analysis job cursor rewound so moved_id is not skipped (ADR 0006).
        let job = faces::load_job(&vault.conn, act_b).unwrap();
        assert_eq!(job.status, "idle");
        assert_eq!(job.total, 2);
        assert!(job.analysed < job.total, "moved photo must be pending analysis");
        let cursor = db::face_job(&vault.conn, act_b).unwrap().cursor_photo_id;
        assert!(cursor < moved_id, "cursor {cursor} must be < moved_id {moved_id}");

        let _ = FakeTrashAdapter::new();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn move_photos_to_activity_rejects_missing_target_and_ignores_same_activity() {
        let (root, mut vault, semester_id, _) = setup_vault("move-edge");
        let ada = add_student(&vault, "Ada");
        let act_a = db::create_activity(&vault.conn, "A", None, None, "2026-09-01", semester_id, None).unwrap();
        let (photo_id, _, _) = add_managed_photo(&vault, Some(act_a), "a.jpg");
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, source) VALUES (?1, ?2, 'manual')",
                params![photo_id, ada],
            )
            .unwrap();

        assert!(move_photos_to_activity(&mut vault, &[photo_id], 9999).is_err());
        assert_eq!(move_photos_to_activity(&mut vault, &[photo_id], act_a).unwrap(), 0);

        let tag_count: i64 = vault
            .conn
            .query_row(
                "SELECT COUNT(*) FROM photo_tags WHERE photo_id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tag_count, 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn move_photos_to_unassigned_keeps_file_and_clears_tags_faces_and_reports_without_touching_coverage() {
        let (root, mut vault, semester_id, english_id) = setup_vault("move-unassigned");
        let ada = add_student(&vault, "Ada");
        let act_a = db::create_activity(
            &vault.conn,
            "Field Trip",
            None,
            None,
            "2026-09-01",
            semester_id,
            Some(english_id),
        )
        .unwrap();
        db::set_photo_count(&vault.conn, act_a, ada, 5).unwrap();

        let (photo_id, rel, abs) = add_managed_photo(&vault, Some(act_a), "trip.jpg");
        let face_id = add_face(&vault, photo_id, Some(ada));
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, face_id, source) VALUES (?1, ?2, ?3, ?4)",
                params![photo_id, ada, face_id, FACE_CHIP],
            )
            .unwrap();
        reports::select(&vault.conn, ada, photo_id, false).unwrap();
        reports::set_done(&vault.conn, ada, semester_id, true).unwrap();

        let moved = move_photos_to_unassigned(&mut vault, &[photo_id]).unwrap();
        assert_eq!(moved, 1);

        // File untouched in assets/
        assert!(abs.is_file());
        assert_eq!(fs::read(&abs).unwrap(), format!("photo-bytes-{photo_id}").into_bytes());

        // activity_id = NULL, path unchanged, face columns cleared
        let (activity_id, stored_path, face_state, unreadable, model): (
            Option<i64>,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = vault
            .conn
            .query_row(
                "SELECT activity_id, path, face_state, unreadable_reason, analysed_model FROM photos WHERE id = ?1",
                params![photo_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .unwrap();
        assert_eq!(activity_id, None);
        assert_eq!(stored_path, rel);
        assert_eq!(face_state, None);
        assert_eq!(unreadable, None);
        assert_eq!(model, None);

        // photo_tags, faces, report_selections cleared
        let tags: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photo_tags WHERE photo_id = ?1", params![photo_id], |r| r.get(0))
            .unwrap();
        let faces_left: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM faces WHERE photo_id = ?1", params![photo_id], |r| r.get(0))
            .unwrap();
        let sels: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM report_selections WHERE photo_id = ?1", params![photo_id], |r| r.get(0))
            .unwrap();
        assert_eq!(tags, 0);
        assert_eq!(faces_left, 0);
        assert_eq!(sels, 0);

        // Report Done cleared and notice recorded
        assert!(!reports::state(&vault.conn, ada, semester_id).unwrap().done);
        let notices = reports::notices(&vault.conn).unwrap();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("Ada"), "{}", notices[0]);

        // Manual Coverage untouched
        let count: i64 = vault
            .conn
            .query_row(
                "SELECT photo_count FROM roster WHERE activity_id = ?1 AND student_id = ?2",
                params![act_a, ada],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 5);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn trash_photo_moves_managed_file_to_os_trash_deletes_row_and_fires_report_notice() {
        let (root, mut vault, semester_id, english_id) = setup_vault("trash-photo");
        let ada = add_student(&vault, "Ada");
        let act = db::create_activity(
            &vault.conn,
            "Art Day",
            None,
            None,
            "2026-09-01",
            semester_id,
            Some(english_id),
        )
        .unwrap();
        let (photo_id, _, abs) = add_managed_photo(&vault, Some(act), "sketch.jpg");
        reports::select(&vault.conn, ada, photo_id, false).unwrap();
        reports::set_done(&vault.conn, ada, semester_id, true).unwrap();

        let trash = FakeTrashAdapter::new();
        trash_photo(&mut vault, photo_id, &trash).unwrap();

        assert_eq!(trash.paths(), vec![abs.clone()]);
        assert!(!abs.exists());
        // Empty ID-scoped parent folder is pruned without removing assets/photos.
        assert!(!abs.parent().unwrap().exists());
        assert!(vault.root.join(ASSETS_DIR_NAME).join("photos").is_dir());

        let exists_in_db: bool = vault
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM photos WHERE id = ?1)",
                params![photo_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!exists_in_db);
        assert!(!reports::state(&vault.conn, ada, semester_id).unwrap().done);
        let notices = reports::notices(&vault.conn).unwrap();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("Ada"), "{}", notices[0]);

        // Also handles a photo whose file is already missing on disk without failing.
        let (missing_id, _, missing_abs) = add_managed_photo(&vault, Some(act), "gone.jpg");
        fs::remove_file(&missing_abs).unwrap();
        trash_photo(&mut vault, missing_id, &trash).unwrap();
        let missing_in_db: bool = vault
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM photos WHERE id = ?1)",
                params![missing_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!missing_in_db);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn partial_trash_failure_removes_already_trashed_rows_and_rejects_traversal_paths() {
        struct FailOnSecondTrash {
            calls: std::sync::atomic::AtomicUsize,
        }
        impl TrashAdapter for FailOnSecondTrash {
            fn trash(&self, path: &Path) -> Result<(), String> {
                let n = self.calls.fetch_add(1, Ordering::SeqCst);
                if n == 1 {
                    return Err("Simulated Trash failure on second file".to_string());
                }
                fs::remove_file(path).map_err(|e| e.to_string())
            }
        }

        assert!(!is_managed_photo_path("assets/photos/../secret.jpg"));
        assert!(!is_managed_photo_path("/abs/assets/photos/1/a.jpg"));
        assert!(is_managed_photo_path("assets/photos/1/a.jpg"));

        let root = scratch_dir("partial-trash");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        let (p1, _, abs1) = add_managed_photo(&vault, None, "one.jpg");
        let (p2, _, abs2) = add_managed_photo(&vault, None, "two.jpg");

        let failing_trash = FailOnSecondTrash {
            calls: std::sync::atomic::AtomicUsize::new(0),
        };
        let err = trash_photos(&mut vault, &[p1, p2], &failing_trash)
            .err()
            .unwrap();
        assert!(err.contains("Simulated Trash failure"));

        // p1 was trashed before failure -> its DB row must be gone (no ghost row).
        assert!(!abs1.exists());
        let p1_exists: bool = vault
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM photos WHERE id = ?1)", params![p1], |r| r.get(0))
            .unwrap();
        assert!(!p1_exists);

        // p2 failed to trash -> both its file and DB row must remain intact.
        assert!(abs2.is_file());
        let p2_exists: bool = vault
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM photos WHERE id = ?1)", params![p2], |r| r.get(0))
            .unwrap();
        assert!(p2_exists);

        fs::remove_dir_all(&root).unwrap();
    }
}
