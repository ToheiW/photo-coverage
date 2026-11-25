use crate::db;
use crate::models::{
    ActivityDetail, ActivitySummary, Photo, RosterEntry, Student, StudentDetail,
    StudentHistoryEntry,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use tauri::State;

pub struct Db(pub Mutex<Connection>);

type CmdResult<T> = Result<T, String>;

fn lock<'a>(state: &'a State<'_, Db>) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state
        .0
        .lock()
        .map_err(|_| "The database lock is poisoned.".to_string())
}

fn sql_err(error: rusqlite::Error) -> String {
    error.to_string()
}

fn clean(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

const SUMMARY_SQL: &str = "\
SELECT a.id, a.name, a.description, a.picture_path, a.date,
       (SELECT COUNT(*) FROM roster r WHERE r.activity_id = a.id) AS roster_count,
       (SELECT COUNT(*) FROM roster r WHERE r.activity_id = a.id AND r.photo_count > 0) AS photographed_count
FROM activities a";

fn summary_from_row(row: &Row) -> rusqlite::Result<ActivitySummary> {
    Ok(ActivitySummary {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        picture_path: row.get(3)?,
        date: row.get(4)?,
        roster_count: row.get(5)?,
        photographed_count: row.get(6)?,
    })
}

fn photo_from_row(row: &Row) -> rusqlite::Result<Photo> {
    let path: String = row.get(2)?;
    let file_name = Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    Ok(Photo {
        id: row.get(0)?,
        activity_id: row.get(1)?,
        student_ids: Vec::new(),
        exists: Path::new(&path).is_file(),
        file_name,
        path,
    })
}

fn list_photos(conn: &Connection, activity_id: i64) -> rusqlite::Result<Vec<Photo>> {
    let mut stmt = conn.prepare(
        "SELECT id, activity_id, path FROM photos
         WHERE activity_id = ?1 ORDER BY id DESC",
    )?;
    let mut photos = stmt
        .query_map(params![activity_id], photo_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut tag_stmt = conn.prepare(
        "SELECT pt.photo_id, pt.student_id
         FROM photo_tags pt JOIN photos p ON p.id = pt.photo_id
         WHERE p.activity_id = ?1 ORDER BY pt.student_id",
    )?;
    let tags = tag_stmt.query_map(params![activity_id], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
    })?;

    let mut by_photo: HashMap<i64, Vec<i64>> = HashMap::new();
    for tag in tags {
        let (photo_id, student_id) = tag?;
        by_photo.entry(photo_id).or_default().push(student_id);
    }
    for photo in &mut photos {
        photo.student_ids = by_photo.remove(&photo.id).unwrap_or_default();
    }

    Ok(photos)
}

fn activity_summary(conn: &Connection, activity_id: i64) -> rusqlite::Result<Option<ActivitySummary>> {
    conn.query_row(
        &format!("{SUMMARY_SQL} WHERE a.id = ?1"),
        params![activity_id],
        summary_from_row,
    )
    .optional()
}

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
            Ok(Student {
                id: row.get(0)?,
                name: row.get(1)?,
                picture_path: row.get(2)?,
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
                Ok(Student {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    picture_path: row.get(2)?,
                    active: row.get::<_, i64>(3)? != 0,
                })
            },
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That student no longer exists.")?;

    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.date, r.photo_count,
                    (SELECT COUNT(*) FROM roster r2 WHERE r2.activity_id = a.id),
                    (SELECT COUNT(*) FROM roster r2
                     WHERE r2.activity_id = a.id AND r2.photo_count > 0)
             FROM roster r JOIN activities a ON a.id = r.activity_id
             WHERE r.student_id = ?1
             ORDER BY a.date DESC, a.id DESC",
        )
        .map_err(sql_err)?;
    let entries = stmt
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
        .map_err(sql_err)?;

    let mut history = Vec::new();
    for entry in entries {
        let (activity_id, activity_name, date, photo_count, roster_count, photographed_count) =
            entry.map_err(sql_err)?;
        let photos = list_photos(&conn, activity_id)
            .map_err(sql_err)?
            .into_iter()
            .filter(|photo| photo.student_ids.contains(&id))
            .collect();
        history.push(StudentHistoryEntry {
            activity_id,
            activity_name,
            date,
            photo_count,
            roster_count,
            photographed_count,
            photos,
        });
    }

    Ok(StudentDetail { student, history })
}

// -------------------------------------------------------------- activities

#[tauri::command]
pub fn list_activities(state: State<'_, Db>) -> CmdResult<Vec<ActivitySummary>> {
    let conn = lock(&state)?;
    let mut stmt = conn
        .prepare(&format!("{SUMMARY_SQL} ORDER BY a.date DESC, a.id DESC"))
        .map_err(sql_err)?;
    let rows = stmt.query_map([], summary_from_row).map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}

#[tauri::command]
pub fn get_activity(state: State<'_, Db>, id: i64) -> CmdResult<ActivityDetail> {
    let conn = lock(&state)?;
    let activity = activity_summary(&conn, id)
        .map_err(sql_err)?
        .ok_or("That activity no longer exists.")?;

    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.name, s.picture_path, s.active, r.photo_count
             FROM roster r JOIN students s ON s.id = r.student_id
             WHERE r.activity_id = ?1
             ORDER BY s.name COLLATE NOCASE",
        )
        .map_err(sql_err)?;
    let roster = stmt
        .query_map(params![id], |row| {
            Ok(RosterEntry {
                student_id: row.get(0)?,
                name: row.get(1)?,
                picture_path: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                photo_count: row.get(4)?,
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    let photos = list_photos(&conn, id).map_err(sql_err)?;

    Ok(ActivityDetail {
        activity,
        roster,
        photos,
    })
}

#[tauri::command]
pub fn create_activity(
    state: State<'_, Db>,
    name: String,
    description: Option<String>,
    picture_path: Option<String>,
    date: String,
) -> CmdResult<i64> {
    let name = clean(&name).ok_or("An activity needs a name.")?;
    let date = clean(&date).ok_or("An activity needs a date.")?;
    let description = description.as_deref().and_then(clean);
    let conn = lock(&state)?;
    db::create_activity(&conn, &name, description.as_deref(), picture_path.as_deref(), &date)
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
) -> CmdResult<()> {
    let name = clean(&name).ok_or("An activity needs a name.")?;
    let date = clean(&date).ok_or("An activity needs a date.")?;
    let description = description.as_deref().and_then(clean);
    let conn = lock(&state)?;
    let changed = conn
        .execute(
            "UPDATE activities SET name = ?2, description = ?3, picture_path = ?4, date = ?5
             WHERE id = ?1",
            params![id, name, description, picture_path, date],
        )
        .map_err(sql_err)?;
    if changed == 0 {
        return Err("That activity no longer exists.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn delete_activity(state: State<'_, Db>, id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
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

// ------------------------------------------------------------------ photos

#[tauri::command]
pub fn add_photos(
    state: State<'_, Db>,
    activity_id: i64,
    paths: Vec<String>,
) -> CmdResult<Vec<Photo>> {
    let conn = lock(&state)?;
    for path in &paths {
        if !Path::new(path).is_file() {
            continue;
        }
        conn.execute(
            "INSERT OR IGNORE INTO photos (activity_id, path) VALUES (?1, ?2)",
            params![activity_id, path],
        )
        .map_err(sql_err)?;
    }
    list_photos(&conn, activity_id).map_err(sql_err)
}

#[tauri::command]
pub fn remove_photo(state: State<'_, Db>, id: i64) -> CmdResult<()> {
    let conn = lock(&state)?;
    conn.execute("DELETE FROM photos WHERE id = ?1", params![id])
        .map_err(sql_err)?;
    Ok(())
}

#[tauri::command]
pub fn set_photo_tags(state: State<'_, Db>, id: i64, student_ids: Vec<i64>) -> CmdResult<()> {
    let conn = lock(&state)?;
    let activity_id: i64 = conn
        .query_row(
            "SELECT activity_id FROM photos WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That photo is no longer in the pile.")?;

    let mut wanted = student_ids;
    wanted.sort_unstable();
    wanted.dedup();

    for student_id in &wanted {
        let on_roster: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM roster WHERE activity_id = ?1 AND student_id = ?2)",
                params![activity_id, student_id],
                |row| row.get(0),
            )
            .map_err(sql_err)?;
        if !on_roster {
            return Err("That student is not on this activity's roster.".to_string());
        }
    }

    let tx = conn.unchecked_transaction().map_err(sql_err)?;
    tx.execute("DELETE FROM photo_tags WHERE photo_id = ?1", params![id])
        .map_err(sql_err)?;
    for student_id in &wanted {
        tx.execute(
            "INSERT OR IGNORE INTO photo_tags (photo_id, student_id) VALUES (?1, ?2)",
            params![id, student_id],
        )
        .map_err(sql_err)?;
    }
    tx.commit().map_err(sql_err)
}

/// Manual whole-activity action: raises each count to its tagged-photo count.
#[tauri::command]
pub fn apply_tag_counts(state: State<'_, Db>, activity_id: i64) -> CmdResult<i64> {
    let conn = lock(&state)?;
    db::apply_tag_counts(&conn, activity_id).map_err(sql_err)
}

#[tauri::command]
pub fn copy_photo_to_clipboard(path: String) -> CmdResult<()> {
    let image = image::open(&path).map_err(|error| format!("Could not read that image: {error}"))?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut clipboard =
        arboard::Clipboard::new().map_err(|error| format!("Clipboard unavailable: {error}"))?;
    clipboard
        .set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: std::borrow::Cow::Owned(rgba.into_raw()),
        })
        .map_err(|error| format!("Could not copy the image: {error}"))
}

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
