use crate::db;
use crate::models::{Category, Semester};
use rusqlite::{params, Connection, OptionalExtension, Row};
use tauri::State;

use super::{clean, lock, sql_err, CmdResult, Db};

// ---------------------------------------------------------------- semesters

const SEMESTER_SQL: &str = "\
SELECT s.id, s.name, s.start_date, s.end_date,
       (SELECT COUNT(*) FROM activities a WHERE a.semester_id = s.id)
FROM semesters s";

fn semester_from_row(row: &Row) -> rusqlite::Result<Semester> {
    Ok(Semester {
        id: row.get(0)?,
        name: row.get(1)?,
        start_date: row.get(2)?,
        end_date: row.get(3)?,
        activity_count: row.get(4)?,
    })
}

pub(crate) fn semester_by_id(conn: &Connection, id: i64) -> CmdResult<Semester> {
    conn.query_row(
        &format!("{SEMESTER_SQL} WHERE s.id = ?1"),
        params![id],
        semester_from_row,
    )
    .optional()
    .map_err(sql_err)?
    .ok_or_else(|| "That semester no longer exists.".to_string())
}

#[tauri::command]
pub fn list_semesters(state: State<'_, Db>) -> CmdResult<Vec<Semester>> {
    let conn = lock(&state)?;
    let mut stmt = conn
        .prepare(&format!(
            "{SEMESTER_SQL} ORDER BY (s.start_date IS NULL), s.start_date DESC, s.id DESC"
        ))
        .map_err(sql_err)?;
    let rows = stmt.query_map([], semester_from_row).map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}

#[tauri::command]
pub fn create_semester(
    state: State<'_, Db>,
    name: String,
    start_date: Option<String>,
    end_date: Option<String>,
) -> CmdResult<Semester> {
    let name = clean(&name).ok_or("A semester needs a name.")?;
    let start_date = start_date.as_deref().and_then(clean);
    let end_date = end_date.as_deref().and_then(clean);
    let conn = lock(&state)?;
    conn.execute(
        "INSERT INTO semesters (name, start_date, end_date) VALUES (?1, ?2, ?3)",
        params![name, start_date, end_date],
    )
    .map_err(sql_err)?;
    semester_by_id(&conn, conn.last_insert_rowid())
}

#[tauri::command]
pub fn update_semester(
    state: State<'_, Db>,
    id: i64,
    name: String,
    start_date: Option<String>,
    end_date: Option<String>,
) -> CmdResult<()> {
    let name = clean(&name).ok_or("A semester needs a name.")?;
    let start_date = start_date.as_deref().and_then(clean);
    let end_date = end_date.as_deref().and_then(clean);
    let conn = lock(&state)?;
    let changed = conn
        .execute(
            "UPDATE semesters SET name = ?2, start_date = ?3, end_date = ?4 WHERE id = ?1",
            params![id, name, start_date, end_date],
        )
        .map_err(sql_err)?;
    if changed == 0 {
        return Err("That semester no longer exists.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn delete_semester(state: State<'_, Db>, id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    let activity_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM activities WHERE semester_id = ?1",
            params![id],
            |row| row.get(0),
        )
        .map_err(sql_err)?;
    if activity_count > 0 {
        return Err(format!(
            "This semester still holds {activity_count} activities. Move or delete them first."
        ));
    }
    conn.execute("DELETE FROM semesters WHERE id = ?1", params![id])
        .map_err(sql_err)?;
    Ok(())
}

#[tauri::command]
pub fn get_selected_semester(state: State<'_, Db>) -> CmdResult<Option<String>> {
    let conn = lock(&state)?;
    db::get_setting(&conn, "selected_semester").map_err(sql_err)
}

#[tauri::command]
pub fn set_selected_semester(state: State<'_, Db>, semester_id: Option<i64>) -> CmdResult<()> {
    let conn = lock(&state)?;
    match semester_id {
        Some(id) => {
            semester_by_id(&conn, id)?;
            db::set_setting(&conn, "selected_semester", &id.to_string()).map_err(sql_err)
        }
        None => db::set_setting(&conn, "selected_semester", "all").map_err(sql_err),
    }
}

#[tauri::command]
pub fn get_orphan_activity_count(state: State<'_, Db>) -> CmdResult<i64> {
    let conn = lock(&state)?;
    db::orphan_activity_count(&conn).map_err(sql_err)
}

#[tauri::command]
pub fn assign_orphan_activities(state: State<'_, Db>, name: String) -> CmdResult<Semester> {
    let name = clean(&name).ok_or("Give this semester a name.")?;
    let conn = lock(&state)?;
    let orphan_count = db::orphan_activity_count(&conn).map_err(sql_err)?;
    if orphan_count == 0 {
        return Err("There are no activities waiting for a semester.".to_string());
    }
    let id = db::assign_orphan_activities(&conn, &name).map_err(sql_err)?;
    db::set_setting(&conn, "selected_semester", &id.to_string()).map_err(sql_err)?;
    semester_by_id(&conn, id)
}

#[tauri::command]
pub fn list_categories(state: State<'_, Db>) -> CmdResult<Vec<Category>> {
    let conn = lock(&state)?;
    let mut stmt = conn
        .prepare("SELECT id, name FROM categories ORDER BY position, id")
        .map_err(sql_err)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })
        .map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}
