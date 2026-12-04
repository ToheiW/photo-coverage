use crate::backup;
use crate::db;
use crate::faces::{self, FaceRuntime};
use crate::inbox_watcher::InboxWatcher;
use crate::vault::migration::{self, MigrationReport, MIGRATION_PROGRESS_EVENT};
use crate::vault::{self, OpenedVault, VaultDiscovery};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};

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
    NeedsMigrationResume {
        vault_path: String,
        remaining_count: usize,
    },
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

fn stop_active_vault_services(app: &AppHandle) {
    if let Some(runtime) = app.try_state::<FaceRuntime>() {
        runtime.stop_all_workers();
    }
    if let Some(watcher) = app.try_state::<InboxWatcher>() {
        watcher.stop();
    }
}

fn clear_active_vault(app: &AppHandle, state: &Db) -> CmdResult<()> {
    stop_active_vault_services(app);
    if let Some(runtime) = app.try_state::<FaceRuntime>() {
        runtime.clear_vault();
    }
    if let Some(originals) = app.try_state::<vault::intake::VerifiedOriginals>() {
        originals.clear();
    }
    state.clear_vault()
}

fn activate_vault(app: &AppHandle, state: &Db, opened: OpenedVault) -> CmdResult<VaultStatus> {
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

    state.set_vault(Some(opened))?;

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
        VaultDiscovery::Ready { vault_path } => {
            if let Some(remaining_count) = migration::check_incomplete_migration(&vault_path)? {
                return Ok(VaultStatus::NeedsMigrationResume {
                    vault_path: vault_path.to_string_lossy().into_owned(),
                    remaining_count,
                });
            }
            let pre_migration = data_dir.join("pre-migration");
            match vault::open_existing_vault(&data_dir, &vault_path, Some(&pre_migration)) {
                Ok(opened) => activate_vault(&app, &state, opened),
                Err(error) => {
                    eprintln!("Configured Vault could not be opened: {error}");
                    Ok(VaultStatus::MissingVault {
                        configured_path: vault_path.to_string_lossy().into_owned(),
                    })
                }
            }
        }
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
pub async fn setup_vault(app: AppHandle, path: String) -> CmdResult<VaultStatus> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Choose a folder for the Vault.".to_string());
    }
    let data_dir = app_data_dir(&app)?;
    let vault_dir = PathBuf::from(trimmed);
    let app_handle = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        // Validate and initialise the new Vault before stopping the current
        // Vault's services so a rejected path never leaves InboxWatcher dead.
        let opened = vault::init_new_vault(&data_dir, &vault_dir)?;
        stop_active_vault_services(&app_handle);
        let state = app_handle.state::<Db>();
        activate_vault(&app_handle, &state, opened)
    })
    .await
    .map_err(|error| format!("Vault setup task failed: {error}"))?
}

#[tauri::command]
pub async fn open_existing_vault(app: AppHandle, path: String) -> CmdResult<VaultStatus> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Choose an existing Vault folder.".to_string());
    }
    let data_dir = app_data_dir(&app)?;
    let pre_migration = data_dir.join("pre-migration");
    let vault_dir = PathBuf::from(trimmed);
    let app_handle = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        // Validate and open the target Vault before stopping active services so
        // picking an invalid folder leaves the current Vault's watcher alive.
        let opened = vault::open_existing_vault(&data_dir, &vault_dir, Some(&pre_migration))?;
        let state = app_handle.state::<Db>();
        if let Some(remaining_count) =
            migration::pending_migration_count_if_in_progress(&opened.conn)?
        {
            clear_active_vault(&app_handle, &state)?;
            return Ok(VaultStatus::NeedsMigrationResume {
                vault_path: opened.root.to_string_lossy().into_owned(),
                remaining_count,
            });
        }
        stop_active_vault_services(&app_handle);
        activate_vault(&app_handle, &state, opened)
    })
    .await
    .map_err(|error| format!("Open Vault task failed: {error}"))?
}

#[tauri::command]
pub async fn run_vault_migration(
    app: AppHandle,
    state: State<'_, Db>,
    path: String,
) -> CmdResult<MigrationReport> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Choose a folder for the Vault.".to_string());
    }
    let data_dir = app_data_dir(&app)?;
    let legacy_db_path = data_dir.join(vault::LEGACY_DB_NAME);
    let pre_migration = data_dir.join("pre-migration");
    let vault_dir = PathBuf::from(trimmed);
    let app_for_progress = app.clone();

    let (opened, report) = tauri::async_runtime::spawn_blocking(move || {
        let (mut opened, safety_path) = migration::initialize_migrated_vault(
            &data_dir,
            &legacy_db_path,
            &vault_dir,
            &pre_migration,
        )?;
        stop_active_vault_services(&app_for_progress);
        let report = migration::migrate_vault_assets(&mut opened, Some(safety_path), |progress| {
            let _ = app_for_progress.emit(MIGRATION_PROGRESS_EVENT, progress);
        })?;
        Ok::<_, String>((opened, report))
    })
    .await
    .map_err(|error| format!("Migration task failed: {error}"))??;

    activate_vault(&app, &state, opened)?;
    Ok(report)
}

#[tauri::command]
pub async fn resume_vault_migration(
    app: AppHandle,
    state: State<'_, Db>,
) -> CmdResult<MigrationReport> {
    let data_dir = app_data_dir(&app)?;
    let config = vault::read_config(&data_dir)?
        .ok_or_else(|| "No Vault is configured to resume migration.".to_string())?;
    let vault_dir = config.vault_path;
    let app_for_progress = app.clone();

    let (opened, report) = tauri::async_runtime::spawn_blocking(move || {
        let mut opened = vault::open_existing_vault(&data_dir, &vault_dir, None)?;
        stop_active_vault_services(&app_for_progress);
        let report = migration::migrate_vault_assets(&mut opened, None, |progress| {
            let _ = app_for_progress.emit(MIGRATION_PROGRESS_EVENT, progress);
        })?;
        Ok::<_, String>((opened, report))
    })
    .await
    .map_err(|error| format!("Migration resume task failed: {error}"))??;

    activate_vault(&app, &state, opened)?;
    Ok(report)
}
