use crate::export;
use crate::models::{
    CategoryCount, ReportActivityPhotos, ReportExportStudent, ReportExportSummary, ReportOverview,
    ReportPhoto, ReportStats, ReportStudent,
};
use crate::reports;
use rusqlite::params;
use std::path::Path;
use tauri::State;

use super::semesters::semester_by_id;
use super::{lock, sql_err, CmdResult, Db};

// ------------------------------------------------------------------ reports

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

    let states = reports::semester_states(&conn, semester_id)?;

    let mut ready = 0;
    let mut one_photo = 0;
    let mut done_count = 0;
    let mut category_counts = vec![0i64; categories.len()];
    let mut report_students = Vec::new();

    for state in &states {
        let warnings = state.warnings();
        let is_ready = state.ready();
        if is_ready {
            ready += 1;
        }
        if state.has_one_photo_activity() {
            one_photo += 1;
        }
        if state.done {
            done_count += 1;
        }
        let activities = state.report_activities();
        for (index, (category_id, _)) in categories.iter().enumerate() {
            if activities.iter().any(|activity| activity.category_id == *category_id) {
                category_counts[index] += 1;
            }
        }

        report_students.push(ReportStudent {
            student_id: state.student_id,
            name: state.name.clone(),
            picture_path: crate::vault::resolve_optional_path(conn.root(), state.picture_path.clone()),
            done: state.done,
            ready: is_ready,
            warnings,
            activities,
        });
    }

    let total = report_students.len() as i64;
    Ok(ReportOverview {
        semester,
        students: report_students,
        stats: ReportStats {
            total,
            ready,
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
    let mut activities = {
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.name, a.date, a.category_id, c.name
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
                Ok(ReportActivityPhotos {
                    activity_id: row.get(0)?,
                    name: row.get(1)?,
                    date: row.get(2)?,
                    category_id: row.get(3)?,
                    category_name: row.get(4)?,
                    photos: Vec::new(),
                })
            })
            .map_err(sql_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sql_err)?
    };

    for activity in &mut activities {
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
        activity.photos = stmt
            .query_map(params![student_id, activity.activity_id], |row| {
                let stored: String = row.get(1)?;
                let full = crate::vault::resolve_path(conn.root(), &stored);
                let path = full.to_string_lossy().into_owned();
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
    }
    Ok(activities)
}

#[tauri::command]
pub fn select_report_photo(
    state: State<'_, Db>,
    student_id: i64,
    photo_id: i64,
    allow_over_limit: bool,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    reports::select(&conn, student_id, photo_id, allow_over_limit)
        .map_err(|refusal| refusal.to_string())
}

#[tauri::command]
pub fn unselect_report_photo(
    state: State<'_, Db>,
    student_id: i64,
    photo_id: i64,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    reports::unselect(&conn, student_id, photo_id)
}

#[tauri::command]
pub fn set_report_done(
    state: State<'_, Db>,
    student_id: i64,
    semester_id: i64,
    done: bool,
) -> CmdResult<()> {
    let conn = lock(&state)?;
    reports::set_done(&conn, student_id, semester_id, done)
}

#[tauri::command]
pub fn list_report_notices(state: State<'_, Db>) -> CmdResult<Vec<String>> {
    let conn = lock(&state)?;
    reports::notices(&conn)
}

#[tauri::command]
pub fn dismiss_report_notices(state: State<'_, Db>) -> CmdResult<()> {
    let conn = lock(&state)?;
    reports::dismiss_notices(&conn)
}

/// Copies each selected photo into a folder per student, named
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
    if !matches!(scope.as_str(), "all" | "ready" | "done") {
        return Err("Choose which students to export.".to_string());
    }

    let states = reports::semester_states(&conn, semester_id)?;

    let mut files: Vec<export::ReportStudentFiles> = Vec::new();

    for state in &states {
        if state.report_activities().is_empty() {
            continue;
        }
        let include = match scope.as_str() {
            "ready" => state.ready(),
            "done" => state.done,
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
            .query_map(params![state.student_id, semester_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(sql_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sql_err)?;

        let safe_student = export::safe_name(&state.name);
        let mut activity_before: Option<i64> = None;
        let mut number = 0;
        let mut student_files = Vec::new();
        for (activity_id, activity_name, path) in rows {
            if activity_before != Some(activity_id) {
                activity_before = Some(activity_id);
                number = 0;
            }
            number += 1;
            let resolved = crate::vault::resolve_path(conn.root(), &path);
            let extension = resolved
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
            student_files.push((resolved, file_name));
        }

        files.push(export::ReportStudentFiles {
            name: state.name.clone(),
            folder: safe_student,
            files: student_files,
            warnings: state.warnings(),
        });
    }

    if files.is_empty() {
        return Err("No students match that choice yet.".to_string());
    }

    let copied = export::copy_reports(Path::new(&destination), files)
        .map_err(|error| format!("Could not export the reports: {error}"))?;

    let mut exported = Vec::new();
    let mut total_missing = Vec::new();
    for result in copied {
        if !result.missing.is_empty() {
            for name in &result.missing {
                total_missing.push(format!("{}: {name}", result.name));
            }
        }
        exported.push(ReportExportStudent {
            name: result.name,
            copied: result.copied,
            missing: result.missing,
            warnings: result.warnings,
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
