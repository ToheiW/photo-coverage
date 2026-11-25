use crate::backup;
use crate::db;
use crate::export;
use crate::faces;
use crate::models::{
    ActivityDetail, ActivitySummary, Category, CategoryCount, FaceActivity, FaceBox, FaceJob,
    FaceProfile, FaceReferenceItem, Photo, ReportActivity, ReportActivityPhotos,
    ReportExportStudent, ReportExportSummary, ReportOverview, ReportPhoto, ReportStats,
    ReportStudent, RosterEntry, Semester, Student, StudentDetail, StudentHistoryEntry,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager, State};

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
       (SELECT COUNT(*) FROM roster r WHERE r.activity_id = a.id AND r.photo_count > 0) AS photographed_count,
       a.semester_id, sem.name, a.category_id, cat.name
FROM activities a
LEFT JOIN semesters sem ON sem.id = a.semester_id
LEFT JOIN categories cat ON cat.id = a.category_id";

fn summary_from_row(row: &Row) -> rusqlite::Result<ActivitySummary> {
    Ok(ActivitySummary {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        picture_path: row.get(3)?,
        date: row.get(4)?,
        roster_count: row.get(5)?,
        photographed_count: row.get(6)?,
        semester_id: row.get(7)?,
        semester_name: row.get(8)?,
        category_id: row.get(9)?,
        category_name: row.get(10)?,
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
        tag_sources: BTreeMap::new(),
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
        "SELECT pt.photo_id, pt.student_id, pt.source
         FROM photo_tags pt JOIN photos p ON p.id = pt.photo_id
         WHERE p.activity_id = ?1 ORDER BY pt.student_id",
    )?;
    let tags = tag_stmt.query_map(params![activity_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut by_photo: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
    for tag in tags {
        let (photo_id, student_id, source) = tag?;
        by_photo.entry(photo_id).or_default().push((student_id, source));
    }
    for photo in &mut photos {
        for (student_id, source) in by_photo.remove(&photo.id).unwrap_or_default() {
            photo.student_ids.push(student_id);
            photo.tag_sources.insert(student_id, source);
        }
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

    let face = face_profile(&conn, id)?;
    Ok(StudentDetail {
        student,
        history,
        face,
    })
}

fn face_profile(conn: &Connection, student_id: i64) -> CmdResult<FaceProfile> {
    let consent: bool = conn
        .query_row(
            "SELECT face_consent FROM students WHERE id = ?1",
            params![student_id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That student no longer exists.")?;

    let mut stmt = conn
        .prepare(
            "SELECT fr.face_id, f.photo_id, f.source_path,
                    f.box_x, f.box_y, f.box_w, f.box_h, p.path
             FROM face_references fr
             JOIN faces f ON f.id = fr.face_id
             LEFT JOIN photos p ON p.id = f.photo_id
             WHERE fr.student_id = ?1
             ORDER BY fr.added_at ASC, fr.rowid ASC",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![student_id], |row| {
            let photo_path: Option<String> = row.get(7)?;
            let source_path: Option<String> = row.get(2)?;
            let path = photo_path.clone().or(source_path);
            let file_name = path.as_deref().and_then(|value| {
                Path::new(value)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
            Ok(FaceReferenceItem {
                face_id: row.get(0)?,
                photo_id: row.get(1)?,
                path,
                file_name,
                enrolment: photo_path.is_none(),
                box_: FaceBox {
                    x: row.get(3)?,
                    y: row.get(4)?,
                    w: row.get(5)?,
                    h: row.get(6)?,
                },
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    Ok(FaceProfile {
        consent,
        reference_count: rows.len() as i64,
        references: rows,
        floor: faces::FLOOR,
    })
}

// -------------------------------------------------------------- activities

#[tauri::command]
pub fn list_activities(
    state: State<'_, Db>,
    semester_id: Option<i64>,
) -> CmdResult<Vec<ActivitySummary>> {
    let conn = lock(&state)?;
    match semester_id {
        Some(semester_id) => {
            let mut stmt = conn
                .prepare(&format!(
                    "{SUMMARY_SQL} WHERE a.semester_id = ?1 ORDER BY a.date DESC, a.id DESC"
                ))
                .map_err(sql_err)?;
            let rows = stmt
                .query_map(params![semester_id], summary_from_row)
                .map_err(sql_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
        }
        None => {
            let mut stmt = conn
                .prepare(&format!("{SUMMARY_SQL} ORDER BY a.date DESC, a.id DESC"))
                .map_err(sql_err)?;
            let rows = stmt.query_map([], summary_from_row).map_err(sql_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
        }
    }
}

#[tauri::command]
pub fn get_activity(state: State<'_, Db>, id: i64) -> CmdResult<ActivityDetail> {
    let conn = lock(&state)?;
    let activity = activity_summary(&conn, id)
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
            Ok(RosterEntry {
                student_id: row.get(0)?,
                name: row.get(1)?,
                picture_path: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                photo_count: row.get(4)?,
                face_tag_count: row.get(5)?,
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    let photos = list_photos(&conn, id).map_err(sql_err)?;
    let faces = faces::activity_faces(&conn, id)?;

    Ok(ActivityDetail {
        activity,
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
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT rs.student_id, s.name, a.semester_id
             FROM report_selections rs
             JOIN students s ON s.id = rs.student_id
             JOIN photos p ON p.id = rs.photo_id
             JOIN activities a ON a.id = p.activity_id
             WHERE a.id = ?1",
        )
        .map_err(sql_err)?;
    let affected = stmt
        .query_map(params![id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
            ))
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    conn.execute("DELETE FROM activities WHERE id = ?1", params![id])
        .map_err(sql_err)?;

    let mut names: Vec<String> = Vec::new();
    for (student_id, name, semester_id) in affected {
        if let Some(semester_id) = semester_id {
            db::clear_report_done(&conn, student_id, semester_id).map_err(sql_err)?;
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if let Some(message) = removal_notice(&names) {
        db::add_report_notice(&conn, &message).map_err(sql_err)?;
    }
    Ok(())
}

fn removal_notice(names: &[String]) -> Option<String> {
    match names.len() {
        0 => None,
        1 => Some(format!(
            "{}: a photo chosen for their report was removed from its activity.",
            names[0]
        )),
        _ => Some(format!(
            "{}: photos chosen for their reports were removed from their activities.",
            names.join(", ")
        )),
    }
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
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT rs.student_id, s.name, a.semester_id
             FROM report_selections rs
             JOIN students s ON s.id = rs.student_id
             JOIN photos p ON p.id = rs.photo_id
             JOIN activities a ON a.id = p.activity_id
             WHERE rs.photo_id = ?1",
        )
        .map_err(sql_err)?;
    let affected = stmt
        .query_map(params![id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
            ))
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    conn.execute("DELETE FROM photos WHERE id = ?1", params![id])
        .map_err(sql_err)?;

    let mut names: Vec<String> = Vec::new();
    for (student_id, name, semester_id) in affected {
        if let Some(semester_id) = semester_id {
            db::clear_report_done(&conn, student_id, semester_id).map_err(sql_err)?;
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if let Some(message) = removal_notice(&names) {
        db::add_report_notice(&conn, &message).map_err(sql_err)?;
    }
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

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutcome {
    pub copied: usize,
    pub missing: Vec<String>,
}

/// Copies the chosen photos into a folder the teacher picked. Photos are
/// deduplicated by id, so a photo tagged to several students is exported once.
#[tauri::command]
pub fn export_photos(
    state: State<'_, Db>,
    photo_ids: Vec<i64>,
    destination: String,
) -> CmdResult<ExportOutcome> {
    let conn = lock(&state)?;
    let destination = PathBuf::from(destination);
    if !destination.is_dir() {
        return Err("Choose an existing folder to export into.".to_string());
    }

    let mut seen = HashSet::new();
    let mut sources = Vec::new();
    for id in photo_ids {
        if !seen.insert(id) {
            continue;
        }
        let path: Option<String> = conn
            .query_row("SELECT path FROM photos WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(sql_err)?;
        if let Some(path) = path {
            sources.push(PathBuf::from(path));
        }
    }

    let outcome = export::copy_into(&destination, &sources)
        .map_err(|error| format!("Could not export the photos: {error}"))?;
    Ok(ExportOutcome {
        copied: outcome.copied,
        missing: outcome.missing,
    })
}

/// Writes the roster of one activity as CSV for the teacher's spreadsheet.
#[tauri::command]
pub fn export_coverage_csv(
    state: State<'_, Db>,
    activity_id: i64,
    destination: String,
) -> CmdResult<usize> {
    let conn = lock(&state)?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(sql_err)?;
    if !exists {
        return Err("That activity no longer exists.".to_string());
    }

    let mut stmt = conn
        .prepare(
            "SELECT s.name, r.photo_count
             FROM roster r JOIN students s ON s.id = r.student_id
             WHERE r.activity_id = ?1
             ORDER BY s.name COLLATE NOCASE",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![activity_id], |row| {
            let photos: i64 = row.get(1)?;
            Ok(export::CoverageRow {
                student: row.get(0)?,
                photos,
                photographed: photos > 0,
            })
        })
        .map_err(sql_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_err)?;

    std::fs::write(&destination, export::coverage_csv(&rows))
        .map_err(|error| format!("Could not save the coverage file: {error}"))?;
    Ok(rows.len())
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
    face_profile(&conn, student_id)
}

#[tauri::command]
pub fn set_face_consent(
    state: State<'_, Db>,
    student_id: i64,
    enabled: bool,
) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    let current: bool = conn
        .query_row(
            "SELECT face_consent FROM students WHERE id = ?1",
            params![student_id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .optional()
        .map_err(sql_err)?
        .ok_or("That student no longer exists.")?;
    db::set_face_consent(&conn, student_id, enabled).map_err(sql_err)?;
    if enabled && !current {
        db::reset_all_analysis(&conn).map_err(sql_err)?;
    }
    if !enabled && current {
        db::forget_face_data(&conn, student_id).map_err(sql_err)?;
    }
    face_profile(&conn, student_id)
}

#[tauri::command]
pub fn add_enrolment_photo(
    app: AppHandle,
    state: State<'_, Db>,
    student_id: i64,
    path: String,
) -> CmdResult<FaceProfile> {
    {
        let conn = lock(&state)?;
        let consent: bool = conn
            .query_row(
                "SELECT face_consent FROM students WHERE id = ?1",
                params![student_id],
                |row| Ok(row.get::<_, i64>(0)? != 0),
            )
            .optional()
            .map_err(sql_err)?
            .ok_or("That student no longer exists.")?;
        if !consent {
            return Err("Turn on face matching for this child first.".to_string());
        }
    }
    if !Path::new(&path).is_file() {
        return Err("That picture is no longer there.".to_string());
    }

    let photo = faces::analyse_for_enrolment(&app, Path::new(&path))?;
    if photo.width == 0 || photo.height == 0 {
        return Err("That picture has no pixels.".to_string());
    }
    let Some(face) = faces::enrolment_face(&photo) else {
        return Err(
            "No clear, straight-on face was found in that picture. Try another one.".to_string(),
        );
    };
    let x = (face.x / photo.width as f32).clamp(0.0, 1.0);
    let y = (face.y / photo.height as f32).clamp(0.0, 1.0);
    let w = (face.w / photo.width as f32).clamp(0.0, 1.0 - x);
    let h = (face.h / photo.height as f32).clamp(0.0, 1.0 - y);

    let conn = lock(&state)?;
    let tx = conn.unchecked_transaction().map_err(sql_err)?;
    tx.execute(
        "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score,
         embedding, source_path, model)
         VALUES (NULL, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            student_id,
            x,
            y,
            w,
            h,
            face.score,
            db::embedding_bytes(&face.embedding),
            path,
            faces::MODEL_ID
        ],
    )
    .map_err(sql_err)?;
    let face_id = tx.last_insert_rowid();
    db::add_face_reference(&tx, student_id, face_id).map_err(sql_err)?;
    tx.commit().map_err(sql_err)?;

    // A photo analysed before this child had any reference could only keep its
    // tags, not the face itself. Mark the library for another pass so opening
    // an activity suggests matches from the new reference too. Adding the same
    // face again is ignored above, so only a real new reference triggers this.
    let added: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM face_references
             WHERE student_id = ?1 AND face_id = ?2)",
            params![student_id, face_id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .map_err(sql_err)?;
    if added {
        db::reset_all_analysis(&conn).map_err(sql_err)?;
    } else {
        // The gallery already knows this face, so the row we just inserted
        // would only be dead weight.
        conn.execute(
            "DELETE FROM faces WHERE id = ?1 AND photo_id IS NULL",
            params![face_id],
        )
        .map_err(sql_err)?;
    }

    face_profile(&conn, student_id)
}

#[tauri::command]
pub fn remove_face_reference(
    state: State<'_, Db>,
    student_id: i64,
    face_id: i64,
) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    db::remove_face_reference(&conn, student_id, face_id).map_err(sql_err)?;
    face_profile(&conn, student_id)
}

#[tauri::command]
pub fn forget_face_data(state: State<'_, Db>, student_id: i64) -> CmdResult<FaceProfile> {
    let conn = lock(&state)?;
    db::forget_face_data(&conn, student_id).map_err(sql_err)?;
    face_profile(&conn, student_id)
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

// ----------------------------------------------------------------- backups

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_ms: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupList {
    pub dir: String,
    pub backups: Vec<BackupInfo>,
}

fn backup_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    let documents = app
        .path()
        .document_dir()
        .map_err(|error| format!("Could not find your Documents folder: {error}"))?;
    Ok(documents.join(backup::FOLDER_NAME))
}

fn backup_info(entry: backup::FileEntry) -> BackupInfo {
    BackupInfo {
        file_name: entry.file_name,
        size_bytes: entry.size,
        modified_ms: entry
            .modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|age| age.as_millis() as u64)
            .unwrap_or(0),
    }
}

fn backup_info_at(path: &Path) -> BackupInfo {
    let metadata = std::fs::metadata(path).ok();
    BackupInfo {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        size_bytes: metadata.as_ref().map(|meta| meta.len()).unwrap_or(0),
        modified_ms: metadata
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|age| age.as_millis() as u64)
            .unwrap_or(0),
    }
}

#[tauri::command]
pub fn list_backups(app: AppHandle) -> CmdResult<BackupList> {
    let dir = backup_dir(&app)?;
    Ok(BackupList {
        dir: dir.to_string_lossy().into_owned(),
        backups: backup::list(&dir).into_iter().map(backup_info).collect(),
    })
}

#[tauri::command]
pub fn backup_now(app: AppHandle, state: State<'_, Db>) -> CmdResult<BackupInfo> {
    let dir = backup_dir(&app)?;
    let conn = lock(&state)?;
    let path = backup::write_snapshot(&conn, &dir)?;
    Ok(backup_info_at(&path))
}

/// Restores a snapshot into the live database. A fresh snapshot of the current
/// state is taken first, and if the restore fails it is put back.
#[tauri::command]
pub fn restore_backup(
    app: AppHandle,
    state: State<'_, Db>,
    file_name: String,
) -> CmdResult<()> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.starts_with('.') {
        return Err("That is not a backup file.".to_string());
    }
    let dir = backup_dir(&app)?;
    let source = dir.join(&file_name);
    if !source.is_file() {
        return Err("That backup is no longer there.".to_string());
    }

    let mut conn = lock(&state)?;
    let safety = backup::write_snapshot(&conn, &dir)?;
    if let Err(error) = backup::restore_into(&source, &mut conn) {
        let _ = backup::restore_into(&safety, &mut conn);
        return Err(error);
    }
    db::migrate(&conn).map_err(sql_err)?;
    db::reset_all_analysis(&conn).map_err(sql_err)?;
    Ok(())
}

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

fn semester_by_id(conn: &Connection, id: i64) -> CmdResult<Semester> {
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

// ------------------------------------------------------------------ reports

/// The activities in one student's report, with how many photos each holds.
fn selected_report_activities(
    conn: &Connection,
    student_id: i64,
    semester_id: i64,
) -> CmdResult<Vec<ReportActivity>> {
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.category_id, c.name, COUNT(*)
             FROM report_selections rs
             JOIN photos p ON p.id = rs.photo_id
             JOIN activities a ON a.id = p.activity_id
             JOIN categories c ON c.id = a.category_id
             WHERE rs.student_id = ?1 AND a.semester_id = ?2
             GROUP BY a.id
             ORDER BY a.date DESC, a.id DESC",
        )
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![student_id, semester_id], |row| {
            Ok(ReportActivity {
                activity_id: row.get(0)?,
                name: row.get(1)?,
                category_id: row.get(2)?,
                category_name: row.get(3)?,
                photo_count: row.get(4)?,
            })
        })
        .map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}

fn report_warnings(activities: &[ReportActivity]) -> Vec<String> {
    let mut warnings = Vec::new();
    for activity in activities {
        if activity.photo_count == 1 {
            warnings.push(format!("1 photo in “{}”", activity.name));
        } else if activity.photo_count > 3 {
            warnings.push(format!("{} photos in “{}”", activity.photo_count, activity.name));
        }
    }
    warnings
}

fn report_complete(activities: &[ReportActivity]) -> bool {
    activities.len() == 2 && activities[0].category_id != activities[1].category_id
}

#[tauri::command]
pub fn get_report_overview(
    state: State<'_, Db>,
    semester_id: i64,
) -> CmdResult<ReportOverview> {
    let conn = lock(&state)?;
    let semester = semester_by_id(&conn, semester_id)?;

    let categories: Vec<(i64, String)> = {
        let mut stmt = conn
            .prepare("SELECT id, name FROM categories ORDER BY position, id")
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
    };

    let students: Vec<(i64, String, Option<String>)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, name, picture_path FROM students
                 WHERE active = 1 ORDER BY name COLLATE NOCASE",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
    };

    let mut completed = 0;
    let mut one_photo = 0;
    let mut done_count = 0;
    let mut category_counts = vec![0i64; categories.len()];
    let mut report_students = Vec::new();

    for (student_id, name, picture_path) in students {
        let activities = selected_report_activities(&conn, student_id, semester_id)?;
        let done: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM report_done
                               WHERE student_id = ?1 AND semester_id = ?2)",
                params![student_id, semester_id],
                |row| row.get(0),
            )
            .map_err(sql_err)?;

        let is_complete = report_complete(&activities);
        if is_complete {
            completed += 1;
        }
        if activities.iter().any(|activity| activity.photo_count == 1) {
            one_photo += 1;
        }
        if done {
            done_count += 1;
        }
        for (index, (category_id, _)) in categories.iter().enumerate() {
            if activities.iter().any(|activity| activity.category_id == *category_id) {
                category_counts[index] += 1;
            }
        }

        report_students.push(ReportStudent {
            student_id,
            name,
            picture_path,
            done,
            completed: is_complete,
            warnings: report_warnings(&activities),
            activities,
        });
    }

    let total = report_students.len() as i64;
    Ok(ReportOverview {
        semester,
        students: report_students,
        stats: ReportStats {
            total,
            completed,
            one_photo,
            done: done_count,
            categories: categories
                .iter()
                .enumerate()
                .map(|(index, (id, name))| CategoryCount {
                    id: *id,
                    name: name.clone(),
                    count: category_counts[index],
                })
                .collect(),
        },
    })
}

#[tauri::command]
pub fn list_report_photos(
    state: State<'_, Db>,
    student_id: i64,
    semester_id: i64,
) -> CmdResult<Vec<ReportActivityPhotos>> {
    let conn = lock(&state)?;
    let activities: Vec<(i64, String, i64, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.name, a.category_id, c.name
                 FROM activities a
                 JOIN categories c ON c.id = a.category_id
                 WHERE a.semester_id = ?2
                   AND (EXISTS(SELECT 1 FROM photos p
                               JOIN photo_tags pt ON pt.photo_id = p.id
                               WHERE p.activity_id = a.id AND pt.student_id = ?1)
                        OR EXISTS(SELECT 1 FROM report_selections rs
                                  JOIN photos p ON p.id = rs.photo_id
                                  WHERE rs.student_id = ?1 AND p.activity_id = a.id))
                 ORDER BY a.date DESC, a.id DESC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map(params![student_id, semester_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
    };

    let mut result = Vec::new();
    for (activity_id, name, category_id, category_name) in activities {
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.path,
                        EXISTS(SELECT 1 FROM photo_tags pt
                               WHERE pt.photo_id = p.id AND pt.student_id = ?1),
                        EXISTS(SELECT 1 FROM report_selections rs
                               WHERE rs.photo_id = p.id AND rs.student_id = ?1)
                 FROM photos p
                 WHERE p.activity_id = ?2
                 ORDER BY p.id DESC",
            )
            .map_err(sql_err)?;
        let photos = stmt
            .query_map(params![student_id, activity_id], |row| {
                let path: String = row.get(1)?;
                let full = Path::new(&path);
                Ok(ReportPhoto {
                    id: row.get(0)?,
                    file_name: full
                        .file_name()
                        .map(|value| value.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone()),
                    exists: full.is_file(),
                    path,
                    tagged: row.get(2)?,
                    selected: row.get(3)?,
                })
            })
            .map_err(sql_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sql_err)?;

        result.push(ReportActivityPhotos {
            activity_id,
            name,
            category_id,
            category_name,
            photos,
        });
    }
    Ok(result)
}

#[tauri::command]
pub fn select_report_photo(
    state: State<'_, Db>,
    student_id: i64,
    photo_id: i64,
    allow_over_limit: bool,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::select_report_photo(&conn, student_id, photo_id, allow_over_limit)
}

#[tauri::command]
pub fn unselect_report_photo(
    state: State<'_, Db>,
    student_id: i64,
    photo_id: i64,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::unselect_report_photo(&conn, student_id, photo_id)
}

#[tauri::command]
pub fn set_report_done(
    state: State<'_, Db>,
    student_id: i64,
    semester_id: i64,
    done: bool,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    if done {
        conn.execute(
            "INSERT OR IGNORE INTO report_done (student_id, semester_id) VALUES (?1, ?2)",
            params![student_id, semester_id],
        )
        .map_err(sql_err)?;
    } else {
        db::clear_report_done(&conn, student_id, semester_id).map_err(sql_err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn list_report_notices(state: State<'_, Db>) -> CmdResult<Vec<String>> {
    let conn = lock(&state)?;
    let mut stmt = conn
        .prepare("SELECT message FROM report_notices ORDER BY id")
        .map_err(sql_err)?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(sql_err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)
}

#[tauri::command]
pub fn dismiss_report_notices(state: State<'_, Db>) -> CmdResult<()> {
    let conn = lock(&state)?;
    conn.execute("DELETE FROM report_notices", [])
        .map_err(sql_err)?;
    Ok(())
}

/// Copies each chosen photo into a folder per student, named
/// "Student Name Activity Name 1.jpg" in photo-pile order.
#[tauri::command]
pub fn export_reports(
    state: State<'_, Db>,
    semester_id: i64,
    destination: String,
    scope: String,
) -> CmdResult<ReportExportSummary> {
    let conn = lock(&state)?;
    semester_by_id(&conn, semester_id)?;
    if !Path::new(&destination).is_dir() {
        return Err("Choose a folder that exists.".to_string());
    }
    if !matches!(scope.as_str(), "all" | "complete" | "done") {
        return Err("Choose which students to export.".to_string());
    }

    let students: Vec<(i64, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, name FROM students WHERE active = 1 ORDER BY name COLLATE NOCASE",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(sql_err)?
    };

    let mut files: Vec<export::ReportStudentFiles> = Vec::new();
    let mut warnings_by_student: Vec<Vec<String>> = Vec::new();

    for (student_id, name) in students {
        let activities = selected_report_activities(&conn, student_id, semester_id)?;
        if activities.is_empty() {
            continue;
        }
        let done: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM report_done
                               WHERE student_id = ?1 AND semester_id = ?2)",
                params![student_id, semester_id],
                |row| row.get(0),
            )
            .map_err(sql_err)?;
        let include = match scope.as_str() {
            "complete" => report_complete(&activities),
            "done" => done,
            _ => true,
        };
        if !include {
            continue;
        }

        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.name, p.path
                 FROM report_selections rs
                 JOIN photos p ON p.id = rs.photo_id
                 JOIN activities a ON a.id = p.activity_id
                 WHERE rs.student_id = ?1 AND a.semester_id = ?2
                 ORDER BY a.date DESC, a.id DESC, p.id DESC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map(params![student_id, semester_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(sql_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sql_err)?;

        let safe_student = export::safe_name(&name);
        let mut activity_before: Option<i64> = None;
        let mut number = 0;
        let mut student_files = Vec::new();
        for (activity_id, activity_name, path) in rows {
            if activity_before != Some(activity_id) {
                activity_before = Some(activity_id);
                number = 0;
            }
            number += 1;
            let extension = Path::new(&path)
                .extension()
                .map(|value| format!(".{}", value.to_string_lossy()))
                .unwrap_or_default();
            let file_name = format!(
                "{} {} {}{}",
                safe_student,
                export::safe_name(&activity_name),
                number,
                extension
            );
            student_files.push((PathBuf::from(path), file_name));
        }

        warnings_by_student.push(report_warnings(&activities));
        files.push(export::ReportStudentFiles {
            name,
            files: student_files,
        });
    }

    if files.is_empty() {
        return Err("No students match that choice yet.".to_string());
    }

    let copied = export::copy_reports(Path::new(&destination), &files)
        .map_err(|error| format!("Could not export the reports: {error}"))?;

    let mut exported = Vec::new();
    let mut total_missing = Vec::new();
    for (index, result) in copied.into_iter().enumerate() {
        if !result.missing.is_empty() {
            for name in &result.missing {
                total_missing.push(format!("{}: {name}", result.name));
            }
        }
        exported.push(ReportExportStudent {
            name: result.name,
            copied: result.copied,
            missing: result.missing,
            warnings: warnings_by_student.get(index).cloned().unwrap_or_default(),
        });
    }

    exported.sort_by_key(|student| (student.warnings.is_empty(), student.name.to_lowercase()));
    let total_copied = exported.iter().map(|student| student.copied).sum();

    Ok(ReportExportSummary {
        folder: destination,
        copied: total_copied,
        missing: total_missing,
        students: exported,
    })
}
