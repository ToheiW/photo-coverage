use rusqlite::{params, Connection, OptionalExtension, Result};
use std::collections::HashSet;
use std::path::Path;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS students (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    picture_path TEXT,
    active       INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS activities (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    description  TEXT,
    picture_path TEXT,
    date         TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS roster (
    activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    photo_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (activity_id, student_id)
);

CREATE TABLE IF NOT EXISTS photos (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    UNIQUE (activity_id, path)
);

CREATE TABLE IF NOT EXISTS photo_tags (
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    PRIMARY KEY (photo_id, student_id)
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_roster_student ON roster(student_id);
CREATE INDEX IF NOT EXISTS idx_photos_activity ON photos(activity_id);
CREATE INDEX IF NOT EXISTS idx_photo_tags_student ON photo_tags(student_id);
CREATE INDEX IF NOT EXISTS idx_activities_date ON activities(date);
"#;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    if has_legacy_photo_student(conn)? {
        migrate_legacy_photo_tags(conn)?;
    }
    Ok(())
}

fn has_legacy_photo_student(conn: &Connection) -> Result<bool> {
    let mut stmt = conn.prepare("PRAGMA table_info(photos)")?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    let columns = names.collect::<Result<Vec<_>>>()?;
    Ok(columns.iter().any(|name| name == "student_id"))
}

/// Older databases stored a single optional student on each photo. Move those
/// tags into photo_tags and rebuild photos without the legacy column.
fn migrate_legacy_photo_tags(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "INSERT OR IGNORE INTO photo_tags (photo_id, student_id)
         SELECT id, student_id FROM photos WHERE student_id IS NOT NULL;

         PRAGMA foreign_keys = OFF;

         CREATE TABLE photos_new (
             id          INTEGER PRIMARY KEY AUTOINCREMENT,
             activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
             path        TEXT NOT NULL,
             UNIQUE (activity_id, path)
         );
         INSERT INTO photos_new (id, activity_id, path)
             SELECT id, activity_id, path FROM photos;
         DROP TABLE photos;
         ALTER TABLE photos_new RENAME TO photos;
         CREATE INDEX IF NOT EXISTS idx_photos_activity ON photos(activity_id);

         PRAGMA foreign_keys = ON;",
    )
}

/// Creates an activity and snapshots the roster from currently active students.
pub fn create_activity(
    conn: &Connection,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO activities (name, description, picture_path, date) VALUES (?1, ?2, ?3, ?4)",
        params![name, description, picture_path, date],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO roster (activity_id, student_id) SELECT ?1, id FROM students WHERE active = 1",
        params![id],
    )?;
    tx.commit()?;
    Ok(id)
}

/// Replaces the roster, preserving the manual photo count of students kept on it.
pub fn set_roster(conn: &Connection, activity_id: i64, student_ids: &[i64]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;

    let existing: Vec<i64> = {
        let mut stmt = tx.prepare("SELECT student_id FROM roster WHERE activity_id = ?1")?;
        let rows = stmt.query_map(params![activity_id], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>>>()?
    };

    let wanted: HashSet<i64> = student_ids.iter().copied().collect();
    let current: HashSet<i64> = existing.iter().copied().collect();

    for student_id in existing.iter().filter(|id| !wanted.contains(id)) {
        tx.execute(
            "DELETE FROM roster WHERE activity_id = ?1 AND student_id = ?2",
            params![activity_id, student_id],
        )?;
    }

    for student_id in student_ids.iter().filter(|id| !current.contains(id)) {
        tx.execute(
            "INSERT INTO roster (activity_id, student_id) VALUES (?1, ?2)",
            params![activity_id, student_id],
        )?;
    }

    tx.commit()
}

/// Returns true when the roster row existed and was updated.
pub fn set_photo_count(
    conn: &Connection,
    activity_id: i64,
    student_id: i64,
    count: i64,
) -> Result<bool> {
    let updated = conn.execute(
        "UPDATE roster SET photo_count = ?3 WHERE activity_id = ?1 AND student_id = ?2",
        params![activity_id, student_id, count.max(0)],
    )?;
    Ok(updated > 0)
}

/// Raises each roster count to the number of photos tagged to that student,
/// never lowering a count. Returns how many rows were raised.
pub fn apply_tag_counts(conn: &Connection, activity_id: i64) -> Result<i64> {
    let tagged_count = "(SELECT COUNT(*) FROM photo_tags pt
         JOIN photos p ON p.id = pt.photo_id
         WHERE p.activity_id = roster.activity_id
           AND pt.student_id = roster.student_id)";

    let changed: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM roster
             WHERE activity_id = ?1 AND photo_count < {tagged_count}"
        ),
        params![activity_id],
        |row| row.get(0),
    )?;

    conn.execute(
        &format!(
            "UPDATE roster SET photo_count = {tagged_count}
             WHERE activity_id = ?1 AND photo_count < {tagged_count}"
        ),
        params![activity_id],
    )?;

    Ok(changed)
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_last_activity_id(conn: &Connection) -> Result<Option<i64>> {
    let Some(raw) = get_setting(conn, "last_activity_id")? else {
        return Ok(None);
    };
    let Ok(id) = raw.parse::<i64>() else {
        return Ok(None);
    };
    conn.query_row(
        "SELECT id FROM activities WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )
    .optional()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        migrate(&conn).unwrap();
        conn
    }

    fn add_student(conn: &Connection, name: &str, active: bool) -> i64 {
        conn.execute(
            "INSERT INTO students (name, active) VALUES (?1, ?2)",
            params![name, active],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn add_photo(conn: &Connection, activity_id: i64, path: &str) -> i64 {
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
            params![activity_id, path],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn tag(conn: &Connection, photo_id: i64, student_id: i64) {
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id) VALUES (?1, ?2)",
            params![photo_id, student_id],
        )
        .unwrap();
    }

    fn counts(conn: &Connection, activity_id: i64) -> Vec<(i64, i64)> {
        conn.prepare(
            "SELECT student_id, photo_count FROM roster
             WHERE activity_id = ?1 ORDER BY student_id",
        )
        .unwrap()
        .query_map(params![activity_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<Vec<_>>>()
        .unwrap()
    }

    #[test]
    fn new_activity_snapshots_active_students_only() {
        let conn = memory_db();
        let active = add_student(&conn, "Ada", true);
        add_student(&conn, "Grace", false);

        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        let roster: Vec<i64> = conn
            .prepare("SELECT student_id FROM roster WHERE activity_id = ?1")
            .unwrap()
            .query_map(params![activity], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();

        assert_eq!(roster, vec![active]);
    }

    #[test]
    fn late_joiner_is_not_missing_from_older_activity() {
        let conn = memory_db();
        create_activity(&conn, "Old Trip", None, None, "2026-01-10").unwrap();
        add_student(&conn, "Newcomer", true);

        let roster_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM roster", [], |row| row.get(0))
            .unwrap();
        assert_eq!(roster_count, 0);
    }

    #[test]
    fn roster_edit_preserves_manual_counts_for_kept_students() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let grace = add_student(&conn, "Grace", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        assert!(set_photo_count(&conn, activity, ada, 3).unwrap());

        set_roster(&conn, activity, &[ada]).unwrap();

        let rows: Vec<(i64, i64)> = conn
            .prepare("SELECT student_id, photo_count FROM roster WHERE activity_id = ?1")
            .unwrap()
            .query_map(params![activity], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();

        assert_eq!(rows, vec![(ada, 3)]);
        assert!(!set_photo_count(&conn, activity, grace, 1).unwrap());
    }

    #[test]
    fn deleting_activity_removes_roster_photos_and_tags() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");
        tag(&conn, photo, ada);

        conn.execute("DELETE FROM activities WHERE id = ?1", params![activity])
            .unwrap();

        let roster: i64 = conn
            .query_row("SELECT COUNT(*) FROM roster", [], |row| row.get(0))
            .unwrap();
        let photos: i64 = conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        let tags: i64 = conn
            .query_row("SELECT COUNT(*) FROM photo_tags", [], |row| row.get(0))
            .unwrap();
        assert_eq!((roster, photos, tags), (0, 0, 0));
    }

    #[test]
    fn one_photo_can_carry_several_tags() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let grace = add_student(&conn, "Grace", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");
        tag(&conn, photo, ada);
        tag(&conn, photo, grace);

        let tags: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM photo_tags WHERE photo_id = ?1",
                params![photo],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tags, 2);
    }

    #[test]
    fn applying_tag_counts_raises_counts_without_lowering_them() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let grace = add_student(&conn, "Grace", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        set_photo_count(&conn, activity, ada, 5).unwrap();

        let first = add_photo(&conn, activity, "/tmp/a.jpg");
        let second = add_photo(&conn, activity, "/tmp/b.jpg");
        tag(&conn, first, ada);
        tag(&conn, second, ada);
        tag(&conn, second, grace);

        let changed = apply_tag_counts(&conn, activity).unwrap();

        assert_eq!(changed, 1);
        assert_eq!(counts(&conn, activity), vec![(ada, 5), (grace, 1)]);
    }

    #[test]
    fn legacy_photo_student_column_migrates_into_tags() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(
            "CREATE TABLE students (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 picture_path TEXT,
                 active INTEGER NOT NULL DEFAULT 1
             );
             CREATE TABLE activities (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 description TEXT,
                 picture_path TEXT,
                 date TEXT NOT NULL
             );
             CREATE TABLE photos (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
                 student_id INTEGER REFERENCES students(id) ON DELETE SET NULL,
                 path TEXT NOT NULL,
                 UNIQUE (activity_id, path)
             );
             CREATE INDEX idx_photos_student ON photos(student_id);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO students (name) VALUES ('Ada')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO activities (name, date) VALUES ('Trip', '2026-09-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO photos (activity_id, student_id, path) VALUES (1, 1, '/tmp/a.jpg')",
            [],
        )
        .unwrap();

        migrate(&conn).unwrap();

        let tags: Vec<(i64, i64)> = conn
            .prepare("SELECT photo_id, student_id FROM photo_tags")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert_eq!(tags, vec![(1, 1)]);

        let has_legacy = has_legacy_photo_student(&conn).unwrap();
        assert!(!has_legacy);

        let photo_path: String = conn
            .query_row("SELECT path FROM photos WHERE id = 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(photo_path, "/tmp/a.jpg");
    }

    #[test]
    fn last_activity_setting_ignores_deleted_activities() {
        let conn = memory_db();
        set_setting(&conn, "last_activity_id", "42").unwrap();
        assert_eq!(get_last_activity_id(&conn).unwrap(), None);

        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01").unwrap();
        set_setting(&conn, "last_activity_id", &activity.to_string()).unwrap();
        assert_eq!(get_last_activity_id(&conn).unwrap(), Some(activity));
    }
}
