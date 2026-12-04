mod backup;
mod commands;
mod coverage;
mod db;
mod export;
mod faces;
mod models;
mod photo_cache;
mod preview;
mod reports;
mod vault;

use std::sync::{Arc, Mutex};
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
    if let Ok(guard) = state.0.lock() {
        if let Some(opened) = guard.as_ref() {
            let _ = db::set_setting(&opened.conn, WINDOW_FRAME_KEY, &raw);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("preview", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(preview::serve(&app, &request));
            });
        })
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let models_dir = faces::resolve_models_dir(app.handle());
            let face_cache = data_dir.join("face-cache");
            // Disposable derived caches stay outside the Vault in OS app data
            // and are swept on a background thread rather than delaying launch.
            {
                let previews = data_dir.join("previews");
                let faces_cache = face_cache.clone();
                std::thread::spawn(move || {
                    photo_cache::sweep(&previews, photo_cache::MAX_AGE);
                    photo_cache::sweep(&faces_cache, photo_cache::MAX_AGE);
                });
            }

            let opened = match vault::discover(&data_dir) {
                Ok(vault::VaultDiscovery::Ready { vault_path }) => {
                    let pre_migration = data_dir.join("pre-migration");
                    match vault::open_existing_vault(&data_dir, &vault_path, Some(&pre_migration)) {
                        Ok(opened) => {
                            db::invalidate_stale_face_models(&opened.conn, faces::MODEL_ID)?;
                            restore_window_frame(app.handle(), &opened.conn);
                            commands::vault::schedule_daily_backup(
                                app.handle(),
                                opened.db_path.clone(),
                            );
                            Some(opened)
                        }
                        Err(error) => {
                            eprintln!("Could not open configured Vault: {error}");
                            None
                        }
                    }
                }
                Ok(
                    vault::VaultDiscovery::MissingVault { .. }
                    | vault::VaultDiscovery::NeedsMigration { .. }
                    | vault::VaultDiscovery::NeedsSetup,
                ) => None,
                Err(error) => {
                    eprintln!("Could not read Vault configuration: {error}");
                    None
                }
            };

            let (vault_root, db_path) = match opened.as_ref() {
                Some(active) => (Some(active.root.clone()), Some(active.db_path.clone())),
                None => (None, None),
            };

            app.manage(faces::FaceRuntime::new(
                vault_root,
                db_path,
                models_dir,
                face_cache,
            ));
            app.manage(commands::Db(Mutex::new(opened)));
            let trash_adapter: Arc<dyn vault::TrashAdapter> = Arc::new(vault::OsTrashAdapter);
            app.manage(trash_adapter);
            app.manage(vault::intake::VerifiedOriginals::new());

            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                save_window_frame(window);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::students::list_students,
            commands::students::create_student,
            commands::students::update_student,
            commands::students::get_student_detail,
            commands::activities::list_activities,
            commands::activities::get_activity,
            commands::activities::create_activity,
            commands::activities::update_activity,
            commands::activities::delete_activity,
            commands::activities::set_roster,
            commands::activities::set_photo_count,
            commands::photos::add_photos,
            commands::photos::trash_import_originals,
            commands::photos::remove_photo,
            commands::photos::set_photo_tags,
            commands::photos::apply_tag_counts,
            commands::photos::export_photos,
            commands::photos::export_coverage_csv,
            commands::photos::copy_photo_to_clipboard,
            commands::faces::get_face_activity,
            commands::faces::start_face_analysis,
            commands::faces::pause_face_analysis,
            commands::faces::cancel_face_analysis,
            commands::faces::retry_unreadable_faces,
            commands::faces::accept_face,
            commands::faces::reject_face,
            commands::faces::dismiss_face,
            commands::faces::undo_face_tags,
            commands::faces::get_reference_gallery,
            commands::faces::set_face_consent,
            commands::faces::add_enrolment_photo,
            commands::faces::remove_face_reference,
            commands::faces::forget_face_data,
            commands::semesters::list_semesters,
            commands::semesters::create_semester,
            commands::semesters::update_semester,
            commands::semesters::delete_semester,
            commands::semesters::get_selected_semester,
            commands::semesters::set_selected_semester,
            commands::semesters::get_orphan_activity_count,
            commands::semesters::assign_orphan_activities,
            commands::semesters::list_categories,
            commands::reports::get_report_overview,
            commands::reports::list_report_photos,
            commands::reports::select_report_photo,
            commands::reports::unselect_report_photo,
            commands::reports::set_report_done,
            commands::reports::list_report_notices,
            commands::reports::dismiss_report_notices,
            commands::reports::export_reports,
            commands::backups::list_backups,
            commands::backups::backup_now,
            commands::backups::restore_backup,
            commands::settings::get_last_activity_id,
            commands::settings::set_last_activity_id,
            commands::vault::get_vault_status,
            commands::vault::setup_vault,
            commands::vault::open_existing_vault,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
