use crate::coverage;
use crate::faces;
use crate::models::{Student, StudentDetail, StudentHistoryEntry};
use rusqlite::{params, OptionalExtension};
use tauri::State;

use super::photos::list_photos;
use super::{clean, lock, sql_err, CmdResult, Db};

// ---------------------------------------------------------------- students

#[tauri::command]
pub fn list_students(state: State<'_, Db>) -> CmdResult<Vec<Student>> {
    let conn = lock(&state)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, name, picture_path, active FROM students
             ORDER BY active DESC, name COLLATE NOCASE",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map([], |row| {
            let picture_path: Option<String> = row.get(2)?;
            Ok(Student {
                id: row.get(0)?,
                name: row.get(1)?,
                picture_path: crate::vault::resolve_optional_path(conn.root(), picture_path),
                active: row.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}

#[tauri::command]
pub fn create_student(
    state: State<'_, Db>,
    name: String,
    picture_path: Option<String>,
) -> CmdResult<Student> {
    let name = clean(&name).ok_or("A student needs a name.")?;
    let conn = lock(&state)?;
    conn.execute(
        "INSERT INTO students (name, picture_path) VALUES (?1, ?2)",
        params![name, picture_path],
    )
    .map_err(sql_err)?;
    Ok(Student {
        id: conn.last_insert_rowid(),
        name,
        picture_path,
        active: true,
    })
}

#[tauri::command]
pub fn update_student(
    state: State<'_, Db>,
    id: i64,
    name: String,
    picture_path: Option<String>,
    active: bool,
) -> CmdResult<()> {
    let name = clean(&name).ok_or("A student needs a name.")?;
    let conn = lock(&state)?;
    let changed = conn
        .execute(
            "UPDATE students SET name = ?2, picture_path = ?3, active = ?4 WHERE id = ?1",
            params![id, name, picture_path, active],
        )
        .map_err(sql_err)?;
    if changed == 0 {
        return Err("That student no longer exists.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn get_student_detail(state: State<'_, Db>, id: i64) -> CmdResult<StudentDetail> {
    let conn = lock(&state)?;
    let student = conn
        .query_row(
            "SELECT id, name, picture_path, active FROM students WHERE id = ?1",
            params![id],
            |row| {
                let picture_path: Option<String> = row.get(2)?;
                Ok(Student {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    picture_path: crate::vault::resolve_optional_path(conn.root(), picture_path),
                    active: row.get::<_, i64>(3)? != 0,
                })
            },
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That student no longer exists.")?;

    let history_sql = format!(
        "SELECT a.id, a.name, a.date, r.photo_count, {}
         FROM roster r JOIN activities a ON a.id = r.activity_id
         WHERE r.student_id = ?1
         ORDER BY a.date DESC, a.id DESC",
        coverage::count_fragment("a")
    );
    let mut stmt = conn.prepare(&history_sql).map_err(sql_err)?;
    let raw_entries = stmt
        .query_map(params![id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    let activity_ids: Vec<i64> = raw_entries.iter().map(|entry| entry.0).collect();
    let mut missing =
        coverage::missing_students_by_activity(&conn, &activity_ids).map_err(sql_err)?;

    let mut history = Vec::with_capacity(raw_entries.len());
    for (activity_id, activity_name, date, photo_count, roster_count, photographed_count) in
        raw_entries
    {
        let photos = list_photos(&conn, activity_id, conn.root())
            .map_err(sql_err)?
            .into_iter()
            .filter(|photo| photo.tag_sources.contains_key(&id))
            .collect();
        history.push(StudentHistoryEntry {
            activity_id,
            activity_name,
            date,
            photo_count,
            roster_count,
            photographed_count,
            missing_students: missing.remove(&activity_id).unwrap_or_default(),
            photos,
        });
    }

    let face = faces::reference_gallery(&conn, id, Some(conn.root()))?;
    Ok(StudentDetail {
        student,
        history,
        face,
    })
}
