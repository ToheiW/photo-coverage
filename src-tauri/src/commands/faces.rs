use crate::db;
use crate::faces;
use crate::models::{FaceActivity, FaceJob, FaceProfile};
use tauri::{AppHandle, State};

use super::{lock, sql_err, CmdResult, Db};

// ------------------------------------------------------------------- faces

#[tauri::command]
pub fn get_face_activity(state: State<'_, Db>, activity_id: i64) -> CmdResult<FaceActivity> {
    let conn = lock(&state)?;
    faces::activity_faces(&conn, activity_id)
}

#[tauri::command]
pub fn start_face_analysis(app: AppHandle, activity_id: i64) -> CmdResult<FaceJob> {
    faces::start_job(&app, activity_id)
}

#[tauri::command]
pub fn pause_face_analysis(app: AppHandle, activity_id: i64) -> CmdResult<FaceJob> {
    faces::pause_job(&app, activity_id)
}

#[tauri::command]
pub fn cancel_face_analysis(app: AppHandle, activity_id: i64) -> CmdResult<FaceJob> {
    faces::cancel_job(&app, activity_id)
}

#[tauri::command]
pub fn retry_unreadable_faces(app: AppHandle, activity_id: i64) -> CmdResult<FaceJob> {
    faces::retry_unreadable(&app, activity_id)
}

#[tauri::command]
pub fn accept_face(
    state: State<'_, Db>,
    face_id: i64,
    student_id: i64,
    source: String,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    faces::accept_face(&conn, face_id, student_id, &source)
}

#[tauri::command]
pub fn reject_face(state: State<'_, Db>, face_id: i64, student_id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    faces::reject_face(&conn, face_id, student_id)
}

#[tauri::command]
pub fn dismiss_face(state: State<'_, Db>, face_id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    faces::dismiss_face(&conn, face_id)
}

#[tauri::command]
pub fn undo_face_tags(state: State<'_, Db>, activity_id: i64) -> CmdResult<i64> {
    let conn = lock(&state)?;
    db::undo_face_tags(&conn, activity_id).map_err(sql_err)
}

#[tauri::command]
pub fn get_face_profile(state: State<'_, Db>, student_id: i64) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    faces::profile(&conn, student_id)
}

#[tauri::command]
pub fn set_face_consent(
    state: State<'_, Db>,
    student_id: i64,
    enabled: bool,
) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    faces::set_consent(&conn, student_id, enabled)
}

#[tauri::command]
pub fn add_enrolment_photo(
    app: AppHandle,
    student_id: i64,
    path: String,
) -> CmdResult<FaceProfile> {
    faces::enrol(&app, student_id, &path)
}

#[tauri::command]
pub fn remove_face_reference(
    state: State<'_, Db>,
    student_id: i64,
    face_id: i64,
) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    db::remove_face_reference(&conn, student_id, face_id).map_err(sql_err)?;
    faces::profile(&conn, student_id)
}

#[tauri::command]
pub fn forget_face_data(state: State<'_, Db>, student_id: i64) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    db::forget_face_data(&conn, student_id).map_err(sql_err)?;
    faces::profile(&conn, student_id)
}
