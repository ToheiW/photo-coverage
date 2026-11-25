mod backup;
mod commands;
mod db;
mod export;
mod faces;
mod models;

use std::sync::Mutex;
use tauri::{Manager, PhysicalPosition, PhysicalSize};

const WINDOW_FRAME_KEY: &str = "window_frame";

#[derive(serde::Deserialize, serde::Serialize)]
struct WindowFrame {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Restores the last window size and position, unless that frame no longer
/// touches a connected display. In that case the configured default wins.
fn restore_window_frame(app: &tauri::AppHandle, conn: &rusqlite::Connection) {
    let Ok(Some(raw)) = db::get_setting(conn, WINDOW_FRAME_KEY) else {
        return;
    };
    let Ok(frame) = serde_json::from_str::<WindowFrame>(&raw) else {
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !frame_touches_monitor(&window, &frame) {
        return;
    }
    let _ = window.set_size(PhysicalSize::new(frame.width, frame.height));
    let _ = window.set_position(PhysicalPosition::new(frame.x, frame.y));
}

fn frame_touches_monitor(window: &tauri::WebviewWindow, frame: &WindowFrame) -> bool {
    let Ok(monitors) = window.available_monitors() else {
        return false;
    };
    let left = i64::from(frame.x);
    let top = i64::from(frame.y);
    let right = left + i64::from(frame.width);
    let bottom = top + i64::from(frame.height);
    monitors.iter().any(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        let m_left = i64::from(origin.x);
        let m_top = i64::from(origin.y);
        let m_right = m_left + i64::from(size.width);
        let m_bottom = m_top + i64::from(size.height);
        left < m_right && m_left < right && top < m_bottom && m_top < bottom
    })
}

/// Remembers the frame on close, ignoring maximised and full-screen states so
/// the window reopens at its normal size.
fn save_window_frame(window: &tauri::Window) {
    if window.is_maximized().unwrap_or(false) || window.is_fullscreen().unwrap_or(false) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    let frame = WindowFrame {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    let Ok(raw) = serde_json::to_string(&frame) else {
        return;
    };
    let Some(state) = window.app_handle().try_state::<commands::Db>() else {
        return;
    };
    if let Ok(conn) = state.0.lock() {
        let _ = db::set_setting(&conn, WINDOW_FRAME_KEY, &raw);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("checklist.db");
            let existed = db_path.exists();
            let connection = db::connect(&db_path)?;

            // The safety copy has to be taken before migrating, so it cannot run
            // on a background thread. Keep it beside the database: Documents is
            // gated behind a macOS consent prompt, and waiting on that prompt
            // here blocks the launch.
            if existed && db::needs_migration(&connection)? {
                let dir = data_dir.join("pre-migration");
                if let Err(error) = backup::write_snapshot(&connection, &dir) {
                    eprintln!("Could not back up before migrating: {error}");
                }
            }

            db::migrate(&connection)?;
            db::invalidate_stale_face_models(&connection, faces::MODEL_ID)?;

            restore_window_frame(app.handle(), &connection);
            let models_dir = faces::resolve_models_dir(app.handle());
            let face_cache = data_dir.join("face-cache");
            app.manage(faces::FaceRuntime::new(
                db_path.clone(),
                models_dir,
                face_cache,
            ));
            app.manage(commands::Db(Mutex::new(connection)));

            // The daily snapshot goes into Documents, where the first write
            // after a rebuild waits on a system consent prompt. Taking it on a
            // second connection keeps that wait off the main thread, so opening
            // the app and going full screen do not hitch.
            let backup_dir = app
                .path()
                .document_dir()
                .ok()
                .map(|documents| documents.join(backup::FOLDER_NAME));
            if let Some(dir) = backup_dir {
                let path = db_path.clone();
                std::thread::spawn(move || {
                    if !backup::is_due(&dir) {
                        return;
                    }
                    if let Err(error) = backup::snapshot_file(&path, &dir) {
                        eprintln!("Could not write the daily backup: {error}");
                    }
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                save_window_frame(window);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_students,
            commands::create_student,
            commands::update_student,
            commands::get_student_detail,
            commands::list_activities,
            commands::get_activity,
            commands::create_activity,
            commands::update_activity,
            commands::delete_activity,
            commands::set_roster,
            commands::set_photo_count,
            commands::add_photos,
            commands::remove_photo,
            commands::set_photo_tags,
            commands::apply_tag_counts,
            commands::export_photos,
            commands::export_coverage_csv,
            commands::copy_photo_to_clipboard,
            commands::list_backups,
            commands::backup_now,
            commands::restore_backup,
            commands::get_last_activity_id,
            commands::set_last_activity_id,
            commands::list_semesters,
            commands::create_semester,
            commands::update_semester,
            commands::delete_semester,
            commands::get_selected_semester,
            commands::set_selected_semester,
            commands::get_orphan_activity_count,
            commands::assign_orphan_activities,
            commands::list_categories,
            commands::get_report_overview,
            commands::list_report_photos,
            commands::select_report_photo,
            commands::unselect_report_photo,
            commands::set_report_done,
            commands::list_report_notices,
            commands::dismiss_report_notices,
            commands::export_reports,
            commands::get_face_activity,
            commands::start_face_analysis,
            commands::pause_face_analysis,
            commands::cancel_face_analysis,
            commands::retry_unreadable_faces,
            commands::accept_face,
            commands::reject_face,
            commands::dismiss_face,
            commands::undo_face_tags,
            commands::get_face_profile,
            commands::set_face_consent,
            commands::add_enrolment_photo,
            commands::remove_face_reference,
            commands::forget_face_data,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
