use crate::backup;
use crate::db;
use crate::faces::{self, FaceRuntime};
use crate::inbox_watcher::InboxWatcher;
use crate::vault::{self, OpenedVault, VaultDiscovery};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

use super::{CmdResult, Db};

#[derive(serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum VaultStatus {
    #[serde(rename_all = "camelCase")]
    Ready { vault_path: String },
    NeedsSetup,
    #[serde(rename_all = "camelCase")]
    NeedsMigration { legacy_db_path: String },
    #[serde(rename_all = "camelCase")]
    MissingVault { configured_path: String },
}

fn app_data_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not find the app data folder: {error}"))
}

pub(crate) fn schedule_daily_backup(app: &AppHandle, db_path: PathBuf) {
    let backup_dir = app
        .path()
        .document_dir()
        .ok()
        .map(|documents| documents.join(backup::FOLDER_NAME));
    if let Some(dir) = backup_dir {
        std::thread::spawn(move || {
            if !backup::is_due(&dir) {
                return;
            }
            if let Err(error) = backup::snapshot_file(&db_path, &dir) {
                eprintln!("Could not write the daily backup: {error}");
            }
        });
    }
}

fn activate_vault(
    app: &AppHandle,
    state: &State<'_, Db>,
    opened: OpenedVault,
) -> CmdResult<VaultStatus> {
    db::invalidate_stale_face_models(&opened.conn, faces::MODEL_ID)
        .map_err(|error| format!("Could not prepare face analysis: {error}"))?;

    let vault_root = opened.root.clone();
    let db_path = opened.db_path.clone();

    if let Some(runtime) = app.try_state::<FaceRuntime>() {
        runtime.set_vault(vault_root.clone(), db_path.clone());
    }

    if let Some(originals) = app.try_state::<vault::intake::VerifiedOriginals>() {
        originals.clear();
    }

    if let Some(watcher) = app.try_state::<InboxWatcher>() {
        let inbox_dir = vault::inbox::inbox_dir(&vault_root);
        if let Err(error) = watcher.watch_dir(inbox_dir, app.clone()) {
            eprintln!("Could not start Inbox watcher: {error}");
        }
    }

    {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| "The database lock is poisoned.".to_string())?;
        *guard = Some(opened);
    }

    schedule_daily_backup(app, db_path);

    Ok(VaultStatus::Ready {
        vault_path: vault_root.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub fn get_vault_status(app: AppHandle, state: State<'_, Db>) -> CmdResult<VaultStatus> {
    if let Some(root) = state.vault_root() {
        return Ok(VaultStatus::Ready {
            vault_path: root.to_string_lossy().into_owned(),
        });
    }
    let data_dir = app_data_dir(&app)?;
    match vault::discover(&data_dir)? {
        VaultDiscovery::Ready { vault_path } => Ok(VaultStatus::Ready {
            vault_path: vault_path.to_string_lossy().into_owned(),
        }),
        VaultDiscovery::NeedsSetup => Ok(VaultStatus::NeedsSetup),
        VaultDiscovery::NeedsMigration { legacy_db_path } => Ok(VaultStatus::NeedsMigration {
            legacy_db_path: legacy_db_path.to_string_lossy().into_owned(),
        }),
        VaultDiscovery::MissingVault { configured_path } => Ok(VaultStatus::MissingVault {
            configured_path: configured_path.to_string_lossy().into_owned(),
        }),
    }
}

#[tauri::command]
pub fn setup_vault(
    app: AppHandle,
    state: State<'_, Db>,
    path: String,
) -> CmdResult<VaultStatus> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose a folder for the Vault.".to_string());
    }
    if let Some(runtime) = app.try_state::<FaceRuntime>() {
        runtime.stop_all_workers();
    }
    if let Some(watcher) = app.try_state::<InboxWatcher>() {
        watcher.stop();
    }
    let data_dir = app_data_dir(&app)?;
    let opened = vault::init_new_vault(&data_dir, Path::new(trimmed))?;
    activate_vault(&app, &state, opened)
}

#[tauri::command]
pub fn open_existing_vault(
    app: AppHandle,
    state: State<'_, Db>,
    path: String,
) -> CmdResult<VaultStatus> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose an existing Vault folder.".to_string());
    }
    if let Some(runtime) = app.try_state::<FaceRuntime>() {
        runtime.stop_all_workers();
    }
    if let Some(watcher) = app.try_state::<InboxWatcher>() {
        watcher.stop();
    }
    let data_dir = app_data_dir(&app)?;
    let pre_migration = data_dir.join("pre-migration");
    let opened = vault::open_existing_vault(&data_dir, Path::new(trimmed), Some(&pre_migration))?;
    activate_vault(&app, &state, opened)
}
