//! The semester Report domain: which activities one student's report holds,
//! whether it follows the rules, and what happens when a selected photo leaves
//! its activity. Everything the command layer used to derive from two SQL
//! queries and three helpers lives behind this module's interface.

use std::collections::{HashMap, HashSet};
use std::fmt;

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::ReportActivity;

/// Sentinel kept for the wire: the fourth photo needs the teacher's consent.
pub const OVER_LIMIT: &str = "MORE_THAN_THREE";

/// Why a photo could not join a report. Rendering one of these always produces
/// the message the teacher already sees.
#[derive(Debug, PartialEq, Eq)]
pub enum ReportRefusal {
    StudentGone,
    PhotoGone,
    ActivityUnsemestered,
    ActivityUncategorised,
    TooManyActivities { first: String, second: String },
    CategoryClash { category: String, other: String },
    OverLimit,
    /// The database itself failed; the message is shown as it came.
    Unavailable(String),
}

impl fmt::Display for ReportRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReportRefusal::StudentGone => write!(formatter, "That student no longer exists."),
            ReportRefusal::PhotoGone => write!(formatter, "That photo is no longer in the pile."),
            ReportRefusal::ActivityUnsemestered => {
                write!(formatter, "That activity has no semester yet.")
            }
            ReportRefusal::ActivityUncategorised => {
                write!(formatter, "That activity has no report category.")
            }
            ReportRefusal::TooManyActivities { first, second } => write!(
                formatter,
                "Reports take two activities. Remove “{first}” or “{second}” first."
            ),
            ReportRefusal::CategoryClash { category, other } => write!(
                formatter,
                "You already have {category}, “{other}”. Reports need two different categories."
            ),
            ReportRefusal::OverLimit => write!(formatter, "{OVER_LIMIT}"),
            ReportRefusal::Unavailable(message) => write!(formatter, "{message}"),
        }
    }
}

/// One activity in a student's report. The category is optional here so the
/// guard can still see an activity that lost its category; the wire projection
/// drops those rows, which is what the screen has always received.
pub struct ReportActivityRow {
    pub activity_id: i64,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub photo_count: i64,
}

/// Everything known about one student's report in one semester.
pub struct ReportState {
    pub student_id: i64,
    pub name: String,
    pub picture_path: Option<String>,
    pub done: bool,
    activities: Vec<ReportActivityRow>,
}

impl ReportState {
    fn categorised(&self) -> impl Iterator<Item = &ReportActivityRow> {
        self.activities
            .iter()
            .filter(|activity| activity.category_id.is_some())
    }

    /// The rows a report screen shows: categorised activities only.
    pub fn report_activities(&self) -> Vec<ReportActivity> {
        self.categorised()
            .filter_map(|activity| {
                Some(ReportActivity {
                    activity_id: activity.activity_id,
                    name: activity.name.clone(),
                    category_id: activity.category_id?,
                    category_name: activity.category_name.clone()?,
                    photo_count: activity.photo_count,
                })
            })
            .collect()
    }

    /// Two activities from two different categories.
    fn has_two_categories(&self) -> bool {
        let mut activities = self.categorised();
        let Some(first) = activities.next() else {
            return false;
        };
        let Some(second) = activities.next() else {
            return false;
        };
        activities.next().is_none() && first.category_id != second.category_id
    }

    /// Two activities from different categories, with two or three photos in each.
    pub fn ready(&self) -> bool {
        self.has_two_categories() && self.warnings().is_empty()
    }

    /// One photo is worth a warning; more than three is worth a bigger one.
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        for activity in self.categorised() {
            if activity.photo_count == 1 {
                warnings.push(format!("1 photo in “{}”", activity.name));
            } else if activity.photo_count > 3 {
                warnings.push(format!(
                    "{} photos in “{}”",
                    activity.photo_count, activity.name
                ));
            }
        }
        warnings
    }

    pub fn has_one_photo_activity(&self) -> bool {
        self.categorised().any(|activity| activity.photo_count == 1)
    }

    /// What would stop this report following the rules. This reads every
    /// activity, uncategorised ones included, because the guard exists to catch
    /// the moment one loses its category.
    pub fn issues(&self) -> Vec<String> {
        let mut issues = Vec::new();
        if self.activities.len() > 2 {
            issues.push(format!("{} activities", self.activities.len()));
        }

        let mut missing_category = false;
        let mut by_category: Vec<(String, usize)> = Vec::new();
        for activity in &self.activities {
            match &activity.category_name {
                Some(name) => match by_category.iter_mut().find(|(known, _)| known == name) {
                    Some((_, count)) => *count += 1,
                    None => by_category.push((name.clone(), 1)),
                },
                None => missing_category = true,
            }
        }
        if missing_category {
            issues.push("an activity without a category".to_string());
        }
        for (name, count) in by_category {
            if count > 1 {
                issues.push(format!("two {name} activities"));
            }
        }
        issues
    }
}

/// The grouped activity rows behind a report: for every student (or just
/// `only`), each activity that holds at least one selected photo, with the
/// number selected. The semester overview and the selection guard both read
/// this one query, so they cannot disagree about which activities a report
/// holds.
fn activity_rows(
    conn: &Connection,
    semester_id: i64,
    only: Option<i64>,
) -> Result<Vec<(i64, ReportActivityRow)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT rs.student_id, a.id, a.name, a.category_id, c.name, COUNT(*)
             FROM report_selections rs
             JOIN photos p ON p.id = rs.photo_id
             JOIN activities a ON a.id = p.activity_id
             LEFT JOIN categories c ON c.id = a.category_id
             WHERE a.semester_id = ?1 AND (?2 IS NULL OR rs.student_id = ?2)
             GROUP BY rs.student_id, a.id
             ORDER BY a.date DESC, a.id DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![semester_id, only], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                ReportActivityRow {
                    activity_id: row.get(1)?,
                    name: row.get(2)?,
                    category_id: row.get(3)?,
                    category_name: row.get(4)?,
                    photo_count: row.get(5)?,
                },
            ))
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())
}

/// Loads one student's report, or every active student's report in the
/// semester when `only` is absent. Both callers share the same row loader.
fn load(
    conn: &Connection,
    semester_id: i64,
    only: Option<i64>,
) -> Result<Vec<ReportState>, String> {
    let students: Vec<(i64, String, Option<String>)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, name, picture_path FROM students
                 WHERE (?1 IS NULL AND active = 1) OR id = ?1
                 ORDER BY name COLLATE NOCASE",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![only], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    let done: HashSet<i64> = {
        let mut stmt = conn
            .prepare(
                "SELECT student_id FROM report_done
                 WHERE semester_id = ?1 AND (?2 IS NULL OR student_id = ?2)",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![semester_id, only], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<HashSet<_>>>()
            .map_err(|error| error.to_string())?
    };

    let mut by_student: HashMap<i64, Vec<ReportActivityRow>> = HashMap::new();
    for (student_id, activity) in activity_rows(conn, semester_id, only)? {
        by_student.entry(student_id).or_default().push(activity);
    }

    Ok(students
        .into_iter()
        .map(|(student_id, name, picture_path)| ReportState {
            student_id,
            name,
            picture_path,
            done: done.contains(&student_id),
            activities: by_student.remove(&student_id).unwrap_or_default(),
        })
        .collect())
}

pub fn state(conn: &Connection, student_id: i64, semester_id: i64) -> Result<ReportState, String> {
    load(conn, semester_id, Some(student_id))?
        .into_iter()
        .next()
        .ok_or_else(|| "That student no longer exists.".to_string())
}

pub fn semester_states(conn: &Connection, semester_id: i64) -> Result<Vec<ReportState>, String> {
    load(conn, semester_id, None)
}

fn clear_done(conn: &Connection, student_id: i64, semester_id: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM report_done WHERE student_id = ?1 AND semester_id = ?2",
        params![student_id, semester_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

fn add_notice(conn: &Connection, message: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO report_notices (message) VALUES (?1)",
        params![message],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn notices(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT message FROM report_notices ORDER BY id")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())
}

pub fn dismiss_notices(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM report_notices", [])
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn set_done(
    conn: &Connection,
    student_id: i64,
    semester_id: i64,
    done: bool,
) -> Result<(), String> {
    if done {
        conn.execute(
            "INSERT OR IGNORE INTO report_done (student_id, semester_id) VALUES (?1, ?2)",
            params![student_id, semester_id],
        )
        .map_err(|error| error.to_string())?;
        Ok(())
    } else {
        clear_done(conn, student_id, semester_id)
    }
}

/// Adds one photo to a student's report after checking the report rules.
pub fn select(
    conn: &Connection,
    student_id: i64,
    photo_id: i64,
    allow_over_limit: bool,
) -> Result<(), ReportRefusal> {
    let unavailable = |error: rusqlite::Error| ReportRefusal::Unavailable(error.to_string());

    let student_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM students WHERE id = ?1)",
            params![student_id],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    if !student_exists {
        return Err(ReportRefusal::StudentGone);
    }

    let photo: Option<(i64, Option<i64>, Option<i64>)> = conn
        .query_row(
            "SELECT p.activity_id, a.semester_id, a.category_id
             FROM photos p JOIN activities a ON a.id = p.activity_id
             WHERE p.id = ?1",
            params![photo_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let Some((activity_id, semester_id, category_id)) = photo else {
        return Err(ReportRefusal::PhotoGone);
    };
    let Some(semester_id) = semester_id else {
        return Err(ReportRefusal::ActivityUnsemestered);
    };
    let Some(category_id) = category_id else {
        return Err(ReportRefusal::ActivityUncategorised);
    };

    let already: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM report_selections
                           WHERE student_id = ?1 AND photo_id = ?2)",
            params![student_id, photo_id],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    if already {
        return Ok(());
    }

    let activities: Vec<ReportActivityRow> = activity_rows(conn, semester_id, Some(student_id))
        .map_err(ReportRefusal::Unavailable)?
        .into_iter()
        .map(|(_, activity)| activity)
        .collect();

    if activities.len() >= 2
        && !activities
            .iter()
            .any(|activity| activity.activity_id == activity_id)
    {
        return Err(ReportRefusal::TooManyActivities {
            first: activities[0].name.clone(),
            second: activities[1].name.clone(),
        });
    }

    if let Some(other) = activities.iter().find(|activity| {
        activity.category_id == Some(category_id) && activity.activity_id != activity_id
    }) {
        return Err(ReportRefusal::CategoryClash {
            category: other
                .category_name
                .clone()
                .unwrap_or_else(|| "that category".to_string()),
            other: other.name.clone(),
        });
    }

    let on_this_activity = activities
        .iter()
        .find(|activity| activity.activity_id == activity_id)
        .map(|activity| activity.photo_count)
        .unwrap_or(0);
    if on_this_activity >= 3 && !allow_over_limit {
        return Err(ReportRefusal::OverLimit);
    }

    conn.execute(
        "INSERT OR IGNORE INTO report_selections (student_id, photo_id) VALUES (?1, ?2)",
        params![student_id, photo_id],
    )
    .map_err(unavailable)?;
    clear_done(conn, student_id, semester_id).map_err(ReportRefusal::Unavailable)
}

pub fn unselect(conn: &Connection, student_id: i64, photo_id: i64) -> Result<(), String> {
    let semester: Option<Option<i64>> = conn
        .query_row(
            "SELECT a.semester_id FROM photos p JOIN activities a ON a.id = p.activity_id
             WHERE p.id = ?1",
            params![photo_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;

    conn.execute(
        "DELETE FROM report_selections WHERE student_id = ?1 AND photo_id = ?2",
        params![student_id, photo_id],
    )
    .map_err(|error| error.to_string())?;

    if let Some(Some(semester_id)) = semester {
        clear_done(conn, student_id, semester_id)?;
    }
    Ok(())
}

fn removal_notice(names: &[String]) -> Option<String> {
    match names.len() {
        0 => None,
        1 => Some(format!(
            "{}: a photo selected for their report was removed from its activity.",
            names[0]
        )),
        _ => Some(format!(
            "{}: photos selected for their reports were removed from their activities.",
            names.join(", ")
        )),
    }
}

/// Clears Done and writes one notice for the students whose report selections
/// point at these photos. Called before the photos (or their activity) go.
pub fn forget_photos(conn: &Connection, photo_ids: &[i64]) -> Result<(), String> {
    let affected: Vec<(i64, String, Option<i64>)> = {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT rs.student_id, s.name, a.semester_id
                 FROM report_selections rs
                 JOIN students s ON s.id = rs.student_id
                 JOIN photos p ON p.id = rs.photo_id
                 JOIN activities a ON a.id = p.activity_id
                 WHERE rs.photo_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let mut affected = Vec::new();
        for photo_id in photo_ids {
            let rows = stmt
                .query_map(params![photo_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(|error| error.to_string())?;
            for row in rows {
                affected.push(row.map_err(|error| error.to_string())?);
            }
        }
        affected
    };

    let mut names: Vec<String> = Vec::new();
    let mut cleared: Vec<(i64, i64)> = Vec::new();
    for (student_id, name, semester_id) in affected {
        if let Some(semester_id) = semester_id {
            if !cleared.contains(&(student_id, semester_id)) {
                clear_done(conn, student_id, semester_id)?;
                cleared.push((student_id, semester_id));
            }
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }

    if let Some(message) = removal_notice(&names) {
        add_notice(conn, &message)?;
    }
    Ok(())
}

/// Refuses an activity edit that would leave an affected student's report
/// breaking the rules. Runs after the write and before the commit, so a refusal
/// rolls the edit back.
pub fn guard_activity_change(
    conn: &Connection,
    activity_id: i64,
    old_semester: Option<i64>,
    old_category: Option<i64>,
    new_semester: i64,
) -> Result<(), String> {
    let row: Option<Option<i64>> = conn
        .query_row(
            "SELECT category_id FROM activities WHERE id = ?1",
            params![activity_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(new_category) = row else {
        return Err("That activity no longer exists.".to_string());
    };

    if old_semester == Some(new_semester) && old_category == new_category {
        return Ok(());
    }

    let affected: Vec<(i64, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT rs.student_id, s.name
                 FROM report_selections rs
                 JOIN photos p ON p.id = rs.photo_id
                 JOIN students s ON s.id = rs.student_id
                 WHERE p.activity_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![activity_id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    for (student_id, _) in &affected {
        conn.execute(
            "DELETE FROM report_done WHERE student_id = ?1 AND semester_id IN (?2, ?3)",
            params![student_id, old_semester, new_semester],
        )
        .map_err(|error| error.to_string())?;
    }

    for (student_id, student_name) in &affected {
        let issues = state(conn, *student_id, new_semester)?.issues();
        if !issues.is_empty() {
            return Err(format!(
                "{student_name} would end up with {}. Fix their report first.",
                issues.join(" and ")
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn scratch() -> (Connection, i64, i64, i64) {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let semester_id = conn.last_insert_rowid();
        let english = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'English'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let ib = conn
            .query_row("SELECT id FROM categories WHERE name = 'IB'", [], |row| {
                row.get(0)
            })
            .unwrap();
        (conn, semester_id, english, ib)
    }

    fn student(conn: &Connection, name: &str) -> i64 {
        conn.execute(
            "INSERT INTO students (name, active) VALUES (?1, 1)",
            params![name],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn activity(conn: &Connection, name: &str, semester_id: i64, category_id: i64) -> i64 {
        db::create_activity(
            conn,
            name,
            None,
            None,
            "2026-09-01",
            semester_id,
            Some(category_id),
        )
        .unwrap()
    }

    fn photo(conn: &Connection, activity_id: i64, path: &str) -> i64 {
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
            params![activity_id, path],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn semester_states_derive_category_rules_and_warnings() {
        let (conn, semester_id, english, ib) = scratch();
        let ada = student(&conn, "Ada");
        let grace = student(&conn, "Grace");
        let poems = activity(&conn, "Poems", semester_id, english);
        let inquiry = activity(&conn, "Inquiry", semester_id, ib);
        let poems_photo = photo(&conn, poems, "/tmp/a.jpg");
        let inquiry_photo = photo(&conn, inquiry, "/tmp/b.jpg");
        select(&conn, ada, poems_photo, false).unwrap();
        select(&conn, ada, inquiry_photo, false).unwrap();
        set_done(&conn, ada, semester_id, true).unwrap();
        select(&conn, grace, poems_photo, false).unwrap();

        let states = semester_states(&conn, semester_id).unwrap();
        assert_eq!(states.len(), 2);
        assert_eq!(states[0].name, "Ada");
        assert!(states[0].has_two_categories());
        assert!(states[0].done);
        assert_eq!(states[0].warnings().len(), 2);
        assert_eq!(states[1].name, "Grace");
        assert!(!states[1].has_two_categories());
        assert!(!states[1].done);
        assert_eq!(states[1].warnings().len(), 1);
        assert!(states[1].has_one_photo_activity());
    }

    #[test]
    fn the_overview_and_the_guard_name_the_same_activities() {
        let (conn, semester_id, english, ib) = scratch();
        let art: i64 = conn
            .query_row("SELECT id FROM categories WHERE name = 'Art'", [], |row| {
                row.get(0)
            })
            .unwrap();
        let ada = student(&conn, "Ada");
        let poems = activity(&conn, "Poems", semester_id, english);
        let inquiry = activity(&conn, "Inquiry", semester_id, ib);
        let sketch = activity(&conn, "Sketch", semester_id, art);
        select(&conn, ada, photo(&conn, poems, "/tmp/a.jpg"), false).unwrap();
        select(&conn, ada, photo(&conn, inquiry, "/tmp/b.jpg"), false).unwrap();
        let extra = photo(&conn, sketch, "/tmp/c.jpg");

        let overview: Vec<String> = state(&conn, ada, semester_id)
            .unwrap()
            .report_activities()
            .into_iter()
            .map(|activity| activity.name)
            .collect();
        assert_eq!(overview, vec!["Inquiry".to_string(), "Poems".to_string()]);

        assert_eq!(
            select(&conn, ada, extra, false).unwrap_err(),
            ReportRefusal::TooManyActivities {
                first: overview[0].clone(),
                second: overview[1].clone(),
            }
        );
    }

    #[test]
    fn forget_photos_clears_done_and_writes_one_notice() {
        let (conn, semester_id, english, _) = scratch();
        let ada = student(&conn, "Ada");
        let grace = student(&conn, "Grace");
        let poems = activity(&conn, "Poems", semester_id, english);
        let ada_photo = photo(&conn, poems, "/tmp/a.jpg");
        let grace_photo = photo(&conn, poems, "/tmp/b.jpg");
        select(&conn, ada, ada_photo, false).unwrap();
        select(&conn, grace, grace_photo, false).unwrap();
        set_done(&conn, ada, semester_id, true).unwrap();
        set_done(&conn, grace, semester_id, true).unwrap();

        forget_photos(&conn, &[ada_photo, grace_photo]).unwrap();

        let done: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_done", [], |row| row.get(0))
            .unwrap();
        assert_eq!(done, 0);
        let messages = notices(&conn).unwrap();
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("Ada"), "{}", messages[0]);
        assert!(messages[0].contains("Grace"), "{}", messages[0]);
    }

    #[test]
    fn refusals_keep_their_wording() {
        assert_eq!(ReportRefusal::StudentGone.to_string(), "That student no longer exists.");
        assert_eq!(ReportRefusal::PhotoGone.to_string(), "That photo is no longer in the pile.");
        assert_eq!(
            ReportRefusal::ActivityUnsemestered.to_string(),
            "That activity has no semester yet."
        );
        assert_eq!(
            ReportRefusal::ActivityUncategorised.to_string(),
            "That activity has no report category."
        );
        assert_eq!(
            ReportRefusal::TooManyActivities {
                first: "Poems".into(),
                second: "Inquiry".into()
            }
            .to_string(),
            "Reports take two activities. Remove “Poems” or “Inquiry” first."
        );
        assert_eq!(
            ReportRefusal::CategoryClash {
                category: "English".into(),
                other: "Poems".into()
            }
            .to_string(),
            "You already have English, “Poems”. Reports need two different categories."
        );
        assert_eq!(ReportRefusal::OverLimit.to_string(), "MORE_THAN_THREE");
    }
}
