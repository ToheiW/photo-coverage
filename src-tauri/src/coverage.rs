//! The one definition of "photographed": a roster row whose manual photo count
//! is above zero.

use rusqlite::{params_from_iter, Connection};
use std::collections::HashMap;

/// SQL for the two correlated count subqueries: the roster size and the number
/// of roster rows with a count above zero. `activities_alias` is the alias the
/// surrounding query gives `activities`, so the correlation is explicit at the
/// call site.
///
/// The column order is fixed — roster count, then photographed count — because
/// callers map the two values by position.
pub fn count_fragment(activities_alias: &str) -> String {
    format!(
        "(SELECT COUNT(*) FROM roster cov \
         WHERE cov.activity_id = {activities_alias}.id) AS roster_count, \
         (SELECT COUNT(*) FROM roster cov \
         WHERE cov.activity_id = {activities_alias}.id AND cov.photo_count > 0) \
         AS photographed_count"
    )
}

/// True when a manual photo count means the student is photographed.
pub fn is_photographed(photo_count: i64) -> bool {
    photo_count > 0
}

/// Unphotographed student names for each requested activity, ordered
/// alphabetically (case-insensitive) to match the roster.
pub fn missing_students_by_activity(
    conn: &Connection,
    activity_ids: &[i64],
) -> rusqlite::Result<HashMap<i64, Vec<String>>> {
    let mut result: HashMap<i64, Vec<String>> = HashMap::new();
    if activity_ids.is_empty() {
        return Ok(result);
    }

    let placeholders = vec!["?"; activity_ids.len()].join(", ");
    let sql = format!(
        "SELECT r.activity_id, s.name
         FROM roster r
         JOIN students s ON s.id = r.student_id
         WHERE r.photo_count <= 0 AND r.activity_id IN ({placeholders})
         ORDER BY s.name COLLATE NOCASE"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(activity_ids.iter().copied()), |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (activity_id, name) = row?;
        result.entry(activity_id).or_default().push(name);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{params, Connection};

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        crate::db::migrate(&conn).unwrap();
        conn
    }

    fn add_student(conn: &Connection, name: &str) -> i64 {
        conn.execute("INSERT INTO students (name) VALUES (?1)", [name])
            .unwrap();
        conn.last_insert_rowid()
    }

    fn semester(conn: &Connection) -> i64 {
        conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn fragment_counts_roster_rows_and_photographed_rows() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada");
        let grace = add_student(&conn, "Grace");
        let linus = add_student(&conn, "Linus");
        let activity =
            crate::db::create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None)
                .unwrap();

        crate::db::set_photo_count(&conn, activity, ada, 0).unwrap();
        crate::db::set_photo_count(&conn, activity, grace, 3).unwrap();
        crate::db::set_photo_count(&conn, activity, linus, 1).unwrap();

        let sql = format!(
            "SELECT {} FROM activities a WHERE a.id = ?1",
            count_fragment("a")
        );
        let (roster_count, photographed_count): (i64, i64) = conn
            .query_row(&sql, params![activity], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();

        assert_eq!((roster_count, photographed_count), (3, 2));
    }

    #[test]
    fn predicate_treats_zero_as_not_photographed() {
        assert!(!is_photographed(0));
        assert!(is_photographed(1));
        assert!(is_photographed(7));
    }

    #[test]
    fn missing_students_returns_unphotographed_names_alphabetically_including_inactive() {
        let conn = memory_db();
        let zoe = add_student(&conn, "zoe");
        let ada = add_student(&conn, "Ada");
        let ben = add_student(&conn, "Ben");
        let chloe = add_student(&conn, "Chloe");
        let activity = crate::db::create_activity(
            &conn,
            "Trip",
            None,
            None,
            "2026-09-01",
            semester(&conn),
            None,
        )
        .unwrap();

        conn.execute("UPDATE students SET active = 0 WHERE id = ?1", [ben])
            .unwrap();
        crate::db::set_photo_count(&conn, activity, zoe, 0).unwrap();
        crate::db::set_photo_count(&conn, activity, ada, 0).unwrap();
        crate::db::set_photo_count(&conn, activity, ben, 0).unwrap();
        crate::db::set_photo_count(&conn, activity, chloe, 2).unwrap();

        let missing = missing_students_by_activity(&conn, &[activity]).unwrap();

        assert_eq!(
            missing.get(&activity).cloned().unwrap_or_default(),
            vec!["Ada".to_string(), "Ben".to_string(), "zoe".to_string()]
        );
    }

    #[test]
    fn missing_students_handles_multiple_activities_and_empty_cases() {
        let conn = memory_db();
        let sem = semester(&conn);
        let ada = add_student(&conn, "Ada");
        let ben = add_student(&conn, "Ben");

        let partial =
            crate::db::create_activity(&conn, "Partial", None, None, "2026-09-01", sem, None)
                .unwrap();
        let all_photographed = crate::db::create_activity(
            &conn,
            "All photographed",
            None,
            None,
            "2026-09-02",
            sem,
            None,
        )
        .unwrap();
        let empty_roster =
            crate::db::create_activity(&conn, "Empty", None, None, "2026-09-03", sem, None)
                .unwrap();

        crate::db::set_photo_count(&conn, partial, ada, 0).unwrap();
        crate::db::set_photo_count(&conn, partial, ben, 1).unwrap();
        crate::db::set_photo_count(&conn, all_photographed, ada, 2).unwrap();
        crate::db::set_photo_count(&conn, all_photographed, ben, 1).unwrap();
        crate::db::set_roster(&conn, empty_roster, &[]).unwrap();

        assert!(missing_students_by_activity(&conn, &[]).unwrap().is_empty());

        let missing = missing_students_by_activity(&conn, &[partial, all_photographed, empty_roster])
            .unwrap();
        assert_eq!(
            missing.get(&partial).cloned().unwrap_or_default(),
            vec!["Ada".to_string()]
        );
        assert!(!missing.contains_key(&all_photographed));
        assert!(!missing.contains_key(&empty_roster));
    }
}
