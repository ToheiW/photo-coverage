use crate::dock_drop::DockDropBuffer;
use crate::vault::inbox::{self, InboxItem, TriageOutcome};
use crate::vault::intake::{self, ImportOutcome, VerifiedOriginals};
use crate::vault::TrashAdapter;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use super::{lock, CmdResult, Db};

#[tauri::command]
pub async fn list_inbox(app: AppHandle) -> CmdResult<Vec<InboxItem>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let vault_root = db_state
            .vault_root()
            .ok_or_else(|| "No Vault is open.".to_string())?;
        inbox::scan_inbox(&vault_root)
    })
    .await
    .map_err(|error| format!("Inbox scan task failed: {error}"))?
}

#[tauri::command]
pub async fn import_to_inbox(app: AppHandle, paths: Vec<String>) -> CmdResult<ImportOutcome> {
    tauri::async_runtime::spawn_blocking(move || {
        let input_paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        // Read vault_root + existing DB hashes briefly, then release the Db
        // mutex before scanning, hashing, and copying files.
        let (vault_root, existing_hashes) = {
            let db_state = app.state::<Db>();
            let guard = lock(&db_state)?;
            let root = guard.root().to_path_buf();
            let hashes = intake::load_existing_hashes(&guard)?;
            (root, hashes)
        };
        let summary = inbox::import_to_inbox_with_hashes(&vault_root, existing_hashes, &input_paths)?;

        let originals = app.state::<VerifiedOriginals>();
        originals.record(summary.verified_originals.iter().cloned());

        Ok(ImportOutcome::from(summary))
    })
    .await
    .map_err(|error| format!("Inbox import task failed: {error}"))?
}

#[tauri::command]
pub async fn triage_inbox_to_activity(
    app: AppHandle,
    relative_paths: Vec<String>,
    activity_id: i64,
) -> CmdResult<TriageOutcome> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        inbox::triage_inbox_to_activity(guard.vault_mut(), &relative_paths, activity_id)
    })
    .await
    .map_err(|error| format!("Could not assign Inbox photos to activity: {error}"))?
}

#[tauri::command]
pub async fn triage_inbox_to_unassigned(
    app: AppHandle,
    relative_paths: Vec<String>,
) -> CmdResult<TriageOutcome> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        inbox::triage_inbox_to_unassigned(guard.vault_mut(), &relative_paths)
    })
    .await
    .map_err(|error| format!("Could not move Inbox photos to Unassigned: {error}"))?
}

#[tauri::command]
pub async fn trash_inbox_items(app: AppHandle, relative_paths: Vec<String>) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let vault_root = db_state
            .vault_root()
            .ok_or_else(|| "No Vault is open.".to_string())?;
        let trash = app.state::<Arc<dyn TrashAdapter>>();
        inbox::trash_inbox_items(&vault_root, &relative_paths, trash.as_ref())
    })
    .await
    .map_err(|error| format!("Could not move Inbox items to Trash: {error}"))?
}

#[tauri::command]
pub fn take_pending_dock_drops(buffer: State<'_, DockDropBuffer>) -> CmdResult<Vec<String>> {
    Ok(buffer.take_pending())
}
