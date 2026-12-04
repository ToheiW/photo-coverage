use crate::models::UnassignedPhoto;
use crate::vault::unassigned;
use crate::vault::TrashAdapter;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use super::{lock, CmdResult, Db};

#[tauri::command]
pub async fn list_unassigned_photos(app: AppHandle) -> CmdResult<Vec<UnassignedPhoto>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let guard = lock(&db_state)?;
        unassigned::list_unassigned_photos(guard.vault())
    })
    .await
    .map_err(|error| format!("Could not list Unassigned photos: {error}"))?
}

#[tauri::command]
pub async fn assign_photos_to_activity(
    app: AppHandle,
    photo_ids: Vec<i64>,
    activity_id: i64,
) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        unassigned::assign_photos_to_activity(guard.vault_mut(), &photo_ids, activity_id)
    })
    .await
    .map_err(|error| format!("Could not assign photos to activity: {error}"))?
}

#[tauri::command]
pub async fn trash_photos(app: AppHandle, photo_ids: Vec<i64>) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let db_state = app.state::<Db>();
        let mut guard = lock(&db_state)?;
        let trash = app.state::<Arc<dyn TrashAdapter>>();
        unassigned::trash_photos(guard.vault_mut(), &photo_ids, trash.as_ref())
    })
    .await
    .map_err(|error| format!("Could not move photos to Trash: {error}"))?
}
