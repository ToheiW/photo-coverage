//! The one definition of "photographed": a roster row whose manual photo count
//! is above zero.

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
}
