use crate::coverage;
use crate::db;
use crate::export;
use crate::faces;
use crate::models::{ActivityDetail, ActivitySummary, RosterEntry};
use crate::reports;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use tauri::State;

use super::photos::list_photos;
use super::{clean, lock, sql_err, CmdResult, Db};

fn summary_sql() -> String {
    format!(
        "SELECT a.id, a.name, a.description, a.picture_path, a.date,
       {}, a.semester_id, sem.name, a.category_id, cat.name
FROM activities a
LEFT JOIN semesters sem ON sem.id = a.semester_id
LEFT JOIN categories cat ON cat.id = a.category_id",
        coverage::count_fragment("a")
    )
}

fn summary_from_row(row: &Row, vault_root: &Path) -> rusqlite::Result<ActivitySummary> {
    let picture_path: Option<String> = row.get(3)?;
    Ok(ActivitySummary {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        picture_path: crate::vault::resolve_optional_path(vault_root, picture_path),
        date: row.get(4)?,
        roster_count: row.get(5)?,
        photographed_count: row.get(6)?,
        missing_students: Vec::new(),
        semester_id: row.get(7)?,
        semester_name: row.get(8)?,
        category_id: row.get(9)?,
        category_name: row.get(10)?,
    })
}
fn activity_summary(
    conn: &Connection,
    activity_id: i64,
    vault_root: &Path,
) -> rusqlite::Result<Option<ActivitySummary>> {
    let mut summary = conn
        .query_row(
            &format!("{} WHERE a.id = ?1", summary_sql()),
            params![activity_id],
            |row| summary_from_row(row, vault_root),
        )
        .optional()?;
    if let Some(ref mut activity) = summary {
        let mut missing = coverage::missing_students_by_activity(conn, &[activity.id])?;
        activity.missing_students = missing.remove(&activity.id).unwrap_or_default();
    }
    Ok(summary)
}
// -------------------------------------------------------------- activities

#[tauri::command]
pub fn list_activities(
    state: State<'_, Db>,
    semester_id: Option<i64>,
) -> CmdResult<Vec<ActivitySummary>> {
    let conn = lock(&state)?;
    let mut activities = match semester_id {
        Some(semester_id) => {
            let mut stmt = conn
                .prepare(&format!(
                    "{} WHERE a.semester_id = ?1 ORDER BY a.date DESC, a.id DESC",
                    summary_sql()
                ))
                .map_err(sql_err)?;
            let rows = stmt
                .query_map(params![semester_id], |row| summary_from_row(row, conn.root()))
                .map_err(sql_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
        }
        None => {
            let mut stmt = conn
                .prepare(&format!("{} ORDER BY a.date DESC, a.id DESC", summary_sql()))
                .map_err(sql_err)?;
            let rows = stmt
                .query_map([], |row| summary_from_row(row, conn.root()))
                .map_err(sql_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
        }
    };
    let ids: Vec<i64> = activities.iter().map(|a| a.id).collect();
    let mut missing = coverage::missing_students_by_activity(&conn, &ids).map_err(sql_err)?;
    for activity in &mut activities {
        activity.missing_students = missing.remove(&activity.id).unwrap_or_default();
    }
    Ok(activities)
}

#[tauri::command]
pub fn get_activity(state: State<'_, Db>, id: i64) -> CmdResult<ActivityDetail> {
    let conn = lock(&state)?;
    let activity = activity_summary(&conn, id, conn.root())
        .map_err(sql_err)?
        .ok_or("That activity no longer exists.")?;

    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.name, s.picture_path, s.active, r.photo_count,
                    (SELECT COUNT(*) FROM photo_tags pt
                     JOIN photos p ON p.id = pt.photo_id
                     WHERE p.activity_id = r.activity_id
                       AND pt.student_id = r.student_id
                       AND pt.source <> 'manual')
             FROM roster r JOIN students s ON s.id = r.student_id
             WHERE r.activity_id = ?1
             ORDER BY s.name COLLATE NOCASE",
        )
        .map_err(sql_err)?;
    let roster = stmt
        .query_map(params![id], |row| {
            let picture_path: Option<String> = row.get(2)?;
            Ok(RosterEntry {
                student_id: row.get(0)?,
                name: row.get(1)?,
                picture_path: crate::vault::resolve_optional_path(conn.root(), picture_path),
                active: row.get::<_, i64>(3)? != 0,
                photo_count: row.get(4)?,
                face_tag_count: row.get(5)?,
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    let photos = list_photos(&conn, id, conn.root()).map_err(sql_err)?;
    let faces = faces::activity_faces(&conn, id)?;
    let export_name = export::safe_name(&activity.name);

    Ok(ActivityDetail {
        activity,
        export_name,
        roster,
        photos,
        faces,
    })
}

#[tauri::command]
pub fn create_activity(
    state: State<'_, Db>,
    name: String,
    description: Option<String>,
    picture_path: Option<String>,
    date: String,
    semester_id: i64,
    category_id: Option<i64>,
) -> CmdResult<i64> {
    let name = clean(&name).ok_or("An activity needs a name.")?;
    let date = clean(&date).ok_or("An activity needs a date.")?;
    let description = description.as_deref().and_then(clean);
    let conn = lock(&state)?;
    let semester_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM semesters WHERE id = ?1)",
            params![semester_id],
            |row| row.get(0),
        )
        .map_err(sql_err)?;
    if !semester_exists {
        return Err("Choose a semester for this activity.".to_string());
    }
    if let Some(category_id) = category_id {
        let category_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1)",
                params![category_id],
                |row| row.get(0),
            )
            .map_err(sql_err)?;
        if !category_exists {
            return Err("That category no longer exists.".to_string());
        }
    }
    db::create_activity(
        &conn,
        &name,
        description.as_deref(),
        picture_path.as_deref(),
        &date,
        semester_id,
        category_id,
    )
    .map_err(sql_err)
}

#[tauri::command]
pub fn update_activity(
    state: State<'_, Db>,
    id: i64,
    name: String,
    description: Option<String>,
    picture_path: Option<String>,
    date: String,
    semester_id: i64,
    category_id: Option<i64>,
) -> CmdResult<()> {
    let name = clean(&name).ok_or("An activity needs a name.")?;
    let date = clean(&date).ok_or("An activity needs a date.")?;
    let description = description.as_deref().and_then(clean);
    let conn = lock(&state)?;
    db::update_activity(
        &conn,
        id,
        &name,
        description.as_deref(),
        picture_path.as_deref(),
        &date,
        semester_id,
        category_id,
    )
}

#[tauri::command]
pub fn delete_activity(state: State<'_, Db>, id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    let photo_ids: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT id FROM photos WHERE activity_id = ?1")
            .map_err(sql_err)?;
        let rows = stmt
            .query_map(params![id], |row| row.get(0))
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
    };
    reports::forget_photos(&conn, &photo_ids)?;
    conn.execute("DELETE FROM activities WHERE id = ?1", params![id])
        .map_err(sql_err)?;
    Ok(())
}

#[tauri::command]
pub fn set_roster(state: State<'_, Db>, activity_id: i64, student_ids: Vec<i64>) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_roster(&conn, activity_id, &student_ids).map_err(sql_err)
}

#[tauri::command]
pub fn set_photo_count(
    state: State<'_, Db>,
    activity_id: i64,
    student_id: i64,
    count: i64,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    let updated =
        db::set_photo_count(&conn, activity_id, student_id, count).map_err(sql_err)?;
    if !updated {
        return Err("That student is not on this activity's roster.".to_string());
    }
    Ok(())
}
