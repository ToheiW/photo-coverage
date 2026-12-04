use crate::backup;
use crate::faces::FaceRuntime;
use crate::vault;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

use super::{lock, CmdResult, Db};

// ----------------------------------------------------------------- backups

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_ms: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupList {
    pub dir: String,
    pub backups: Vec<BackupInfo>,
}

fn backup_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    let documents = app
        .path()
        .document_dir()
        .map_err(|error| format!("Could not find your Documents folder: {error}"))?;
    Ok(documents.join(backup::FOLDER_NAME))
}

/// The one mapping from a backup file to the wire shape. The list and the
/// single read both go through it.
fn backup_info(file_name: String, size: u64, modified: Option<SystemTime>) -> BackupInfo {
    BackupInfo {
        file_name,
        size_bytes: size,
        modified_ms: modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|age| age.as_millis() as u64)
            .unwrap_or(0),
    }
}

fn backup_info_at(path: &Path) -> BackupInfo {
    let metadata = std::fs::metadata(path).ok();
    backup_info(
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        metadata.as_ref().map(|meta| meta.len()).unwrap_or(0),
        metadata.and_then(|meta| meta.modified().ok()),
    )
}

#[tauri::command]
pub fn list_backups(app: AppHandle) -> CmdResult<BackupList> {
    let dir = backup_dir(&app)?;
    Ok(BackupList {
        dir: dir.to_string_lossy().into_owned(),
        backups: backup::list(&dir)
            .into_iter()
            .map(|entry| backup_info(entry.file_name, entry.size, entry.modified))
            .collect(),
    })
}

#[tauri::command]
pub fn backup_now(app: AppHandle, state: State<'_, Db>) -> CmdResult<BackupInfo> {
    let dir = backup_dir(&app)?;
    let conn = lock(&state)?;
    let path = backup::write_snapshot(&conn, &dir)?;
    Ok(backup_info_at(&path))
}

/// Restores a snapshot into the live database. A fresh snapshot of the current
/// state is taken first, and if the restore fails it is put back.
#[tauri::command]
pub async fn restore_backup(app: AppHandle, file_name: String) -> CmdResult<()> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.starts_with('.') {
        return Err("That is not a backup file.".to_string());
    }
    let dir = backup_dir(&app)?;
    let source = dir.join(&file_name);
    if !source.is_file() {
        return Err("That backup is no longer there.".to_string());
    }

    tauri::async_runtime::spawn_blocking(move || {
        if let Some(runtime) = app.try_state::<FaceRuntime>() {
            runtime.stop_all_workers();
        }
        let state = app.state::<Db>();
        let mut guard = lock(&state)?;
        vault::restore_backup_in_place(guard.vault_mut(), &source, &dir)
    })
    .await
    .map_err(|error| format!("Restore task failed: {error}"))?
}
