use crate::coverage;
use crate::db;
use crate::export;
use crate::models::Photo;
use crate::vault::intake::{self, ImportOutcome, VerifiedOriginals};
use crate::vault::TrashAdapter;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use super::{lock, sql_err, CmdResult, Db};

fn photo_from_row(row: &Row, vault_root: &Path) -> rusqlite::Result<Photo> {
    let stored: String = row.get(2)?;
    let resolved = crate::vault::resolve_path(vault_root, &stored);
    let path = resolved.to_string_lossy().into_owned();
    let file_name = resolved
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    Ok(Photo {
        id: row.get(0)?,
        activity_id: row.get(1)?,
        tag_sources: BTreeMap::new(),
        exists: resolved.is_file(),
        file_name,
        path,
    })
}

pub(crate) fn list_photos(
    conn: &Connection,
    activity_id: i64,
    vault_root: &Path,
) -> rusqlite::Result<Vec<Photo>> {
    let mut stmt = conn.prepare(
        "SELECT id, activity_id, path FROM photos
         WHERE activity_id = ?1 ORDER BY id DESC",
    )?;
    let mut photos = stmt
        .query_map(params![activity_id], |row| photo_from_row(row, vault_root))?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut tag_stmt = conn.prepare(
        "SELECT pt.photo_id, pt.student_id, pt.source
         FROM photo_tags pt JOIN photos p ON p.id = pt.photo_id
         WHERE p.activity_id = ?1 ORDER BY pt.student_id",
    )?;
    let tags = tag_stmt.query_map(params![activity_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut by_photo: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
    for tag in tags {
        let (photo_id, student_id, source) = tag?;
        by_photo.entry(photo_id).or_default().push((student_id, source));
    }
    for photo in &mut photos {
        for (student_id, source) in by_photo.remove(&photo.id).unwrap_or_default() {
            photo.tag_sources.insert(student_id, source);
        }
    }

    Ok(photos)
}

// ------------------------------------------------------------------ photos

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPhotosOutcome {
    pub photos: Vec<Photo>,
    #[serde(flatten)]
    pub summary: ImportOutcome,
}

#[tauri::command]
pub async fn add_photos(
    app: AppHandle,
    activity_id: i64,
    paths: Vec<String>,
) -> CmdResult<ImportPhotosOutcome> {
    tauri::async_runtime::spawn_blocking(move || {
        let input_paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let prepared = intake::prepare_intake(&input_paths)?;

        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        let summary = intake::commit_activity_import(guard.vault_mut(), activity_id, prepared)?;
        let photos = list_photos(&guard, activity_id, guard.root()).map_err(sql_err)?;
        drop(guard);

        let originals = app.state::<VerifiedOriginals>();
        originals.record(summary.verified_originals.iter().cloned());

        Ok(ImportPhotosOutcome {
            photos,
            summary: ImportOutcome::from(summary),
        })
    })
    .await
    .map_err(|error| format!("Photo import task failed: {error}"))?
}

#[tauri::command]
pub async fn trash_import_originals(app: AppHandle, paths: Vec<String>) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let vault_root = db_state
            .vault_root()
            .ok_or_else(|| "No Vault is open.".to_string())?;
        let targets: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let originals = app.state::<VerifiedOriginals>();
        let trash = app.state::<Arc<dyn TrashAdapter>>();
        originals.trash_originals(&vault_root, &targets, trash.as_ref())
    })
    .await
    .map_err(|error| format!("Could not move originals to Trash: {error}"))?
}

/// Shared off-lock photo trash implementation used by both Activity and
/// Unassigned trash commands: reads targets under a brief Db lock, runs OS
/// Trash I/O lock-free, then deletes DB rows for all trashed photos.
pub(crate) fn trash_photos_off_lock(app: &AppHandle, photo_ids: &[i64]) -> CmdResult<usize> {
    let (vault_root, targets) = {
        let db_state = app.state::<Db>();
        let guard = lock(&db_state)?;
        let root = guard.root().to_path_buf();
        let targets = crate::vault::photos::collect_trash_targets(&guard, &root, photo_ids)?;
        (root, targets)
    };
    if targets.is_empty() {
        return Ok(0);
    }

    let trash = app.state::<Arc<dyn TrashAdapter>>();
    let (trashed_ids, trash_err) =
        crate::vault::photos::trash_target_files(&vault_root, &targets, trash.as_ref());

    {
        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        crate::vault::photos::delete_trashed_photo_rows(&mut guard, &trashed_ids)?;
    }

    if let Some(error) = trash_err {
        return Err(error);
    }
    Ok(trashed_ids.len())
}

#[tauri::command]
pub async fn trash_photo(app: AppHandle, id: i64) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || trash_photos_off_lock(&app, &[id]).map(|_| ()))
        .await
        .map_err(|error| format!("Could not move photo to Trash: {error}"))?
}

#[tauri::command]
pub fn move_photos_to_activity(
    state: State<'_, Db>,
    photo_ids: Vec<i64>,
    activity_id: i64,
) -> CmdResult<usize> {
    let mut guard = lock(&state)?;
    crate::vault::photos::move_photos_to_activity(guard.vault_mut(), &photo_ids, activity_id)
}

#[tauri::command]
pub fn move_photos_to_unassigned(
    state: State<'_, Db>,
    photo_ids: Vec<i64>,
) -> CmdResult<usize> {
    let mut guard = lock(&state)?;
    crate::vault::photos::move_photos_to_unassigned(guard.vault_mut(), &photo_ids)
}

pub(crate) fn set_photo_tags_in_conn(
    conn: &Connection,
    id: i64,
    student_ids: Vec<i64>,
) -> CmdResult<()> {
    let activity_id: Option<i64> = conn
        .query_row(
            "SELECT activity_id FROM photos WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That photo is no longer in the pile.")?;
    let Some(activity_id) = activity_id else {
        return Err("Unassigned photos cannot be tagged until assigned to an activity.".to_string());
    };

    let mut wanted = student_ids;
    wanted.sort_unstable();
    wanted.dedup();

    for student_id in &wanted {
        let on_roster: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM roster WHERE activity_id = ?1 AND student_id = ?2)",
                params![activity_id, student_id],
                |row| row.get(0),
            )
            .map_err(sql_err)?;
        if !on_roster {
            return Err("That student is not on this activity's roster.".to_string());
        }
    }

    let tx = conn.unchecked_transaction().map_err(sql_err)?;
    tx.execute("DELETE FROM photo_tags WHERE photo_id = ?1", params![id])
        .map_err(sql_err)?;
    for student_id in &wanted {
        tx.execute(
            "INSERT OR IGNORE INTO photo_tags (photo_id, student_id) VALUES (?1, ?2)",
            params![id, student_id],
        )
        .map_err(sql_err)?;
    }
    tx.commit().map_err(sql_err)
}

#[tauri::command]
pub fn set_photo_tags(state: State<'_, Db>, id: i64, student_ids: Vec<i64>) -> CmdResult<()> {
    let conn = lock(&state)?;
    set_photo_tags_in_conn(&conn, id, student_ids)
}

/// Manual whole-activity action: raises each count to its tagged-photo count.
#[tauri::command]
pub fn apply_tag_counts(state: State<'_, Db>, activity_id: i64) -> CmdResult<i64> {
    let conn = lock(&state)?;
    db::apply_tag_counts(&conn, activity_id).map_err(sql_err)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutcome {
    pub copied: usize,
    pub missing: Vec<String>,
}

pub(crate) fn export_photos_in_vault(
    vault: &crate::vault::OpenedVault,
    photo_ids: Vec<i64>,
    destination: &Path,
) -> CmdResult<ExportOutcome> {
    if !destination.is_dir() {
        return Err("Choose an existing folder to export into.".to_string());
    }

    let mut seen = HashSet::new();
    let mut sources = Vec::new();
    for id in photo_ids {
        if !seen.insert(id) {
            continue;
        }
        let path: Option<String> = vault
            .conn
            .query_row("SELECT path FROM photos WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(sql_err)?;
        if let Some(path) = path {
            sources.push(vault.resolve(&path));
        }
    }

    let outcome = export::copy_into(destination, &sources)
        .map_err(|error| format!("Could not export the photos: {error}"))?;
    Ok(ExportOutcome {
        copied: outcome.copied,
        missing: outcome.missing,
    })
}

/// Copies the chosen photos into a folder the teacher picked. Photos are
/// deduplicated by id, so a photo tagged to several students is exported once.
#[tauri::command]
pub fn export_photos(
    state: State<'_, Db>,
    photo_ids: Vec<i64>,
    destination: String,
) -> CmdResult<ExportOutcome> {
    let guard = lock(&state)?;
    export_photos_in_vault(guard.vault(), photo_ids, Path::new(&destination))
}

/// Writes the roster of one activity as CSV for the teacher's spreadsheet.
#[tauri::command]
pub fn export_coverage_csv(
    state: State<'_, Db>,
    activity_id: i64,
    destination: String,
) -> CmdResult<usize> {
    let conn = lock(&state)?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(sql_err)?;
    if !exists {
        return Err("That activity no longer exists.".to_string());
    }

    let mut stmt = conn
        .prepare(
            "SELECT s.name, r.photo_count
             FROM roster r JOIN students s ON s.id = r.student_id
             WHERE r.activity_id = ?1
             ORDER BY s.name COLLATE NOCASE",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![activity_id], |row| {
            let photos: i64 = row.get(1)?;
            Ok(export::CoverageRow {
                student: row.get(0)?,
                photos,
                photographed: coverage::is_photographed(photos),
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    std::fs::write(&destination, export::coverage_csv(&rows))
        .map_err(|error| format!("Could not save the coverage file: {error}"))?;
    Ok(rows.len())
}

#[tauri::command]
pub fn copy_photo_to_clipboard(state: State<'_, Db>, path: String) -> CmdResult<()> {
    let vault_root = state.vault_root();
    let resolved = crate::vault::resolve_preview_path(vault_root.as_deref(), &path)?;
    let image =
        image::open(&resolved).map_err(|error| format!("Could not read that image: {error}"))?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut clipboard =
        arboard::Clipboard::new().map_err(|error| format!("Clipboard unavailable: {error}"))?;
    clipboard
        .set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: std::borrow::Cow::Owned(rgba.into_raw()),
        })
        .map_err(|error| format!("Could not copy the image: {error}"))
}
