mod commands;
mod db;
mod models;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let connection = db::open(&data_dir.join("checklist.db"))?;
            app.manage(commands::Db(Mutex::new(connection)));
            Ok(())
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
            commands::copy_photo_to_clipboard,
            commands::get_last_activity_id,
            commands::set_last_activity_id,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
