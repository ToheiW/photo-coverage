use crate::db;
use tauri::State;

use super::{lock, sql_err, CmdResult, Db};

// ---------------------------------------------------------------- settings

#[tauri::command]
pub fn get_last_activity_id(state: State<'_, Db>) -> CmdResult<Option<i64>> {
    let conn = lock(&state)?;
    db::get_last_activity_id(&conn).map_err(sql_err)
}

#[tauri::command]
pub fn set_last_activity_id(state: State<'_, Db>, activity_id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_setting(&conn, "last_activity_id", &activity_id.to_string()).map_err(sql_err)
}
