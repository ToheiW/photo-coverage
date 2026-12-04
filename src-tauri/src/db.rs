use rusqlite::{params, Connection, OptionalExtension, Result};
use std::collections::HashSet;
use std::path::Path;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS students (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    picture_path TEXT,
    active       INTEGER NOT NULL DEFAULT 1,
    face_consent INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS semesters (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    start_date TEXT,
    end_date   TEXT
);

CREATE TABLE IF NOT EXISTS categories (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL UNIQUE,
    position INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS activities (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    description  TEXT,
    picture_path TEXT,
    date         TEXT NOT NULL,
    semester_id  INTEGER REFERENCES semesters(id),
    category_id  INTEGER REFERENCES categories(id)
);

CREATE TABLE IF NOT EXISTS roster (
    activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    photo_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (activity_id, student_id)
);

CREATE TABLE IF NOT EXISTS photos (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    activity_id        INTEGER REFERENCES activities(id) ON DELETE SET NULL,
    path               TEXT NOT NULL,
    content_hash       TEXT,
    face_state         TEXT,
    unreadable_reason  TEXT,
    analysed_model     TEXT
);

CREATE TABLE IF NOT EXISTS faces (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    photo_id           INTEGER REFERENCES photos(id) ON DELETE CASCADE,
    student_id         INTEGER REFERENCES students(id) ON DELETE CASCADE,
    box_x              REAL NOT NULL,
    box_y              REAL NOT NULL,
    box_w              REAL NOT NULL,
    box_h              REAL NOT NULL,
    score              REAL NOT NULL,
    embedding          BLOB,
    matched_student_id INTEGER REFERENCES students(id) ON DELETE SET NULL,
    source_path        TEXT,
    model              TEXT NOT NULL,
    dismissed          INTEGER NOT NULL DEFAULT 0,
    created_at         TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK ((photo_id IS NULL) <> (student_id IS NULL))
);

CREATE TABLE IF NOT EXISTS photo_tags (
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    face_id    INTEGER REFERENCES faces(id) ON DELETE SET NULL,
    source     TEXT NOT NULL DEFAULT 'manual',
    PRIMARY KEY (photo_id, student_id)
);

CREATE TABLE IF NOT EXISTS face_references (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    face_id    INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
    added_at   TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (student_id, face_id)
);

CREATE TABLE IF NOT EXISTS face_rejections (
    face_id    INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    PRIMARY KEY (face_id, student_id)
);

CREATE TABLE IF NOT EXISTS face_jobs (
    activity_id     INTEGER PRIMARY KEY REFERENCES activities(id) ON DELETE CASCADE,
    status          TEXT NOT NULL DEFAULT 'idle',
    cursor_photo_id INTEGER NOT NULL DEFAULT 0,
    message         TEXT,
    updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS report_selections (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    PRIMARY KEY (student_id, photo_id)
);

CREATE TABLE IF NOT EXISTS report_done (
    student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    semester_id INTEGER NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
    PRIMARY KEY (student_id, semester_id)
);

CREATE TABLE IF NOT EXISTS report_notices (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    message    TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_roster_student ON roster(student_id);
CREATE INDEX IF NOT EXISTS idx_photos_activity ON photos(activity_id);
CREATE INDEX IF NOT EXISTS idx_photo_tags_student ON photo_tags(student_id);
CREATE INDEX IF NOT EXISTS idx_activities_date ON activities(date);
CREATE INDEX IF NOT EXISTS idx_report_selections_student ON report_selections(student_id);
CREATE INDEX IF NOT EXISTS idx_report_selections_photo ON report_selections(photo_id);
CREATE INDEX IF NOT EXISTS idx_report_done_semester ON report_done(semester_id);
CREATE INDEX IF NOT EXISTS idx_faces_photo ON faces(photo_id);
CREATE INDEX IF NOT EXISTS idx_faces_student ON faces(student_id);
CREATE INDEX IF NOT EXISTS idx_faces_matched ON faces(matched_student_id);
CREATE INDEX IF NOT EXISTS idx_face_references_student ON face_references(student_id);
"#;

pub const SCHEMA_VERSION: i64 = 5;

pub fn connect(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    Ok(conn)
}

/// True when opening this database would change its schema, which is the cue
/// to take a backup before touching it.
pub fn needs_migration(conn: &Connection) -> Result<bool> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version < SCHEMA_VERSION || has_legacy_photo_student(conn)?)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    if has_legacy_photo_student(conn)? {
        migrate_legacy_photo_tags(conn)?;
    }
    ensure_column(conn, "activities", "semester_id", "INTEGER REFERENCES semesters(id)")?;
    ensure_column(conn, "activities", "category_id", "INTEGER REFERENCES categories(id)")?;
    ensure_column(conn, "students", "face_consent", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "photos", "face_state", "TEXT")?;
    ensure_column(conn, "photos", "unreadable_reason", "TEXT")?;
    ensure_column(conn, "photos", "analysed_model", "TEXT")?;
    if needs_v5_photos_rebuild(conn)? {
        migrate_photos_to_v5(conn)?;
    }
    ensure_column(conn, "photo_tags", "face_id", "INTEGER REFERENCES faces(id) ON DELETE SET NULL")?;
    ensure_column(conn, "photo_tags", "source", "TEXT NOT NULL DEFAULT 'manual'")?;
    // Progress is derived from the cursor and the photo count now (ADR 0006),
    // so the stored counters have no reader left.
    drop_column_if_present(conn, "face_jobs", "total")?;
    drop_column_if_present(conn, "face_jobs", "analysed")?;
    conn.execute_batch(
        "INSERT OR IGNORE INTO categories (name, position) VALUES
             ('English', 1), ('IB', 2), ('Art', 3);
         CREATE INDEX IF NOT EXISTS idx_activities_semester ON activities(semester_id);
         CREATE INDEX IF NOT EXISTS idx_photos_content_hash ON photos(content_hash);
         CREATE UNIQUE INDEX IF NOT EXISTS idx_photos_vault_path
             ON photos(path)
             WHERE path NOT LIKE '/%'
               AND path NOT LIKE '\\%'
               AND path NOT LIKE '_:\\%'
               AND path NOT LIKE '_:/%';
         -- This one waits for ensure_column above: older databases do not have
         -- photo_tags.face_id when the base schema is applied.
         CREATE INDEX IF NOT EXISTS idx_photo_tags_face ON photo_tags(face_id);",
    )?;
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
}

/// Adds a column only when an older database does not have it yet. The table
/// and column names are fixed strings, never user input.
fn ensure_column(conn: &Connection, table: &str, column: &str, declaration: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>>>()?;
    if names.iter().any(|name| name == column) {
        return Ok(());
    }
    conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {declaration}"))
}

/// Drops a column only when an older database still has it. The table and
/// column names are fixed strings, never user input.
fn drop_column_if_present(conn: &Connection, table: &str, column: &str) -> Result<()> {
    if !column_exists(conn, table, column)? {
        return Ok(());
    }
    conn.execute_batch(&format!("ALTER TABLE {table} DROP COLUMN {column}"))
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>>>()?;
    Ok(names.iter().any(|name| name == column))
}

fn has_legacy_photo_student(conn: &Connection) -> Result<bool> {
    let mut stmt = conn.prepare("PRAGMA table_info(photos)")?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    let columns = names.collect::<Result<Vec<_>>>()?;
    Ok(columns.iter().any(|name| name == "student_id"))
}

fn needs_v5_photos_rebuild(conn: &Connection) -> Result<bool> {
    let mut stmt = conn.prepare("PRAGMA table_info(photos)")?;
    let columns = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, i64>(3)?))
        })?
        .collect::<Result<Vec<_>>>()?;
    let activity_not_null = columns
        .iter()
        .any(|(name, notnull)| name == "activity_id" && *notnull != 0);
    let has_content_hash = columns.iter().any(|(name, _)| name == "content_hash");
    Ok(activity_not_null || !has_content_hash)
}

/// Rebuilds `photos` for v5: nullable `activity_id` (`ON DELETE SET NULL`) for
/// Unassigned photos, globally unique vault-relative `path` (via partial unique
/// index so legacy external paths shared across activities survive until asset
/// migration rewrites each row to its own ID-scoped path), and indexed `content_hash`.
fn migrate_photos_to_v5(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let rebuild = (|| -> Result<()> {
        conn.execute_batch(
            "BEGIN IMMEDIATE;

             CREATE TABLE photos_v5 (
                 id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                 activity_id        INTEGER REFERENCES activities(id) ON DELETE SET NULL,
                 path               TEXT NOT NULL,
                 content_hash       TEXT,
                 face_state         TEXT,
                 unreadable_reason  TEXT,
                 analysed_model     TEXT
             );
             INSERT INTO photos_v5
                 (id, activity_id, path, face_state, unreadable_reason, analysed_model)
                 SELECT id, activity_id, path, face_state, unreadable_reason, analysed_model
                 FROM photos
                 ORDER BY id ASC;
             DROP TABLE photos;
             ALTER TABLE photos_v5 RENAME TO photos;
             CREATE INDEX IF NOT EXISTS idx_photos_activity ON photos(activity_id);
             CREATE INDEX IF NOT EXISTS idx_photos_content_hash ON photos(content_hash);
             CREATE UNIQUE INDEX IF NOT EXISTS idx_photos_vault_path
                 ON photos(path)
                 WHERE path NOT LIKE '/%'
                   AND path NOT LIKE '\\%'
                   AND path NOT LIKE '_:\\%'
                   AND path NOT LIKE '_:/%';

             COMMIT;",
        )
    })();
    if rebuild.is_err() {
        let _ = conn.execute_batch("ROLLBACK;");
    }
    let fk_restore = conn.pragma_update(None, "foreign_keys", "ON");
    rebuild.and(fk_restore)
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

/// Inserts an activity row and snapshots the roster from currently active
/// students on an existing connection or transaction.
pub fn insert_activity_and_roster(
    conn: &Connection,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
    semester_id: i64,
    category_id: Option<i64>,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO activities (name, description, picture_path, date, semester_id, category_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![name, description, picture_path, date, semester_id, category_id],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO roster (activity_id, student_id) SELECT ?1, id FROM students WHERE active = 1",
        params![id],
    )?;
    Ok(id)
}

/// Creates an activity and snapshots the roster from currently active students.
#[cfg(test)]
pub fn create_activity(
    conn: &Connection,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
    semester_id: i64,
    category_id: Option<i64>,
) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let id = insert_activity_and_roster(
        &tx,
        name,
        description,
        picture_path,
        date,
        semester_id,
        category_id,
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

// -------------------------------------------------------------------- faces

use crate::faces::{BACKFILL, DUPLICATE_SIMILARITY, FACE_CHIP, GALLERY_CAP, REVIEW_QUEUE, WAS_FACE};

pub struct FaceJobRow {
    pub status: String,
    pub cursor_photo_id: i64,
    pub message: Option<String>,
}

pub fn embedding_bytes(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

pub fn embedding_values(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

pub fn consented_count(conn: &Connection, activity_id: i64) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM roster r JOIN students s ON s.id = r.student_id
         WHERE r.activity_id = ?1 AND s.face_consent = 1",
        params![activity_id],
        |row| row.get(0),
    )
}

pub fn set_face_consent(conn: &Connection, student_id: i64, enabled: bool) -> Result<()> {
    conn.execute(
        "UPDATE students SET face_consent = ?2 WHERE id = ?1",
        params![student_id, enabled as i64],
    )?;
    Ok(())
}

/// Marks every photo for another analysis pass. Face rows and tags are kept:
/// re-analysis reattaches a tag to the box it overlaps, so nothing the teacher
/// accepted is lost.
pub fn reset_all_analysis(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "UPDATE photos SET face_state = NULL, unreadable_reason = NULL, analysed_model = NULL;
         UPDATE face_jobs SET status = 'idle', cursor_photo_id = 0, message = NULL;",
    )
}

/// A model change invalidates embeddings, so affected photos are re-analysed
/// on their next visit rather than comparing across two vector spaces.
pub fn invalidate_stale_face_models(conn: &Connection, model: &str) -> Result<()> {
    conn.execute(
        "UPDATE face_jobs SET status = 'idle', cursor_photo_id = 0, message = NULL
         WHERE activity_id IN (
             SELECT DISTINCT activity_id FROM photos
             WHERE activity_id IS NOT NULL AND analysed_model IS NOT NULL AND analysed_model <> ?1
         )",
        params![model],
    )?;
    conn.execute(
        "UPDATE photos SET face_state = NULL, unreadable_reason = NULL, analysed_model = NULL
         WHERE analysed_model IS NOT NULL AND analysed_model <> ?1",
        params![model],
    )?;
    Ok(())
}

pub fn ensure_face_job(conn: &Connection, activity_id: i64) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO face_jobs (activity_id) VALUES (?1)",
        params![activity_id],
    )?;
    Ok(())
}

pub fn face_job(conn: &Connection, activity_id: i64) -> Result<FaceJobRow> {
    ensure_face_job(conn, activity_id)?;
    conn.query_row(
        "SELECT status, cursor_photo_id, message
         FROM face_jobs WHERE activity_id = ?1",
        params![activity_id],
        |row| {
            Ok(FaceJobRow {
                status: row.get(0)?,
                cursor_photo_id: row.get(1)?,
                message: row.get(2)?,
            })
        },
    )
}

pub fn set_face_job_status(
    conn: &Connection,
    activity_id: i64,
    status: &str,
    message: Option<&str>,
) -> Result<()> {
    ensure_face_job(conn, activity_id)?;
    conn.execute(
        "UPDATE face_jobs SET status = ?2, message = ?3, updated_at = datetime('now')
         WHERE activity_id = ?1",
        params![activity_id, status, message],
    )?;
    Ok(())
}

pub fn reset_face_job(conn: &Connection, activity_id: i64) -> Result<()> {
    ensure_face_job(conn, activity_id)?;
    conn.execute(
        "UPDATE face_jobs
         SET status = 'idle', cursor_photo_id = 0, message = NULL
         WHERE activity_id = ?1",
        params![activity_id],
    )?;
    Ok(())
}

/// Adds one face to a child's gallery. Nearly identical references are skipped
/// and the capped gallery drops its oldest non-enrolment face first.
pub fn add_face_reference(conn: &Connection, student_id: i64, face_id: i64) -> Result<()> {
    let raw: Option<Option<Vec<u8>>> = conn
        .query_row(
            "SELECT embedding FROM faces WHERE id = ?1",
            params![face_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(Some(bytes)) = raw else {
        return Ok(());
    };
    let candidate = embedding_values(&bytes);

    let mut stmt = conn.prepare(
        "SELECT f.embedding FROM face_references fr JOIN faces f ON f.id = fr.face_id
         WHERE fr.student_id = ?1 AND f.embedding IS NOT NULL",
    )?;
    let existing = stmt
        .query_map(params![student_id], |row| row.get::<_, Vec<u8>>(0))?
        .collect::<Result<Vec<_>>>()?;
    for other in existing {
        let values = embedding_values(&other);
        let similarity: f32 = candidate.iter().zip(&values).map(|(a, b)| a * b).sum();
        if similarity > DUPLICATE_SIMILARITY {
            return Ok(());
        }
    }

    conn.execute(
        "INSERT OR IGNORE INTO face_references (student_id, face_id) VALUES (?1, ?2)",
        params![student_id, face_id],
    )?;

    let mut stmt = conn.prepare(
        "SELECT fr.face_id FROM face_references fr JOIN faces f ON f.id = fr.face_id
         WHERE fr.student_id = ?1 AND f.student_id IS NULL
         ORDER BY fr.added_at ASC, fr.rowid ASC",
    )?;
    let non_enrolment = stmt
        .query_map(params![student_id], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>>>()?;
    let extra = non_enrolment.len() as i64 - GALLERY_CAP;
    for face_id in non_enrolment.into_iter().take(extra.max(0) as usize) {
        conn.execute(
            "DELETE FROM face_references WHERE student_id = ?1 AND face_id = ?2",
            params![student_id, face_id],
        )?;
    }
    Ok(())
}

pub fn remove_face_reference(conn: &Connection, student_id: i64, face_id: i64) -> Result<()> {
    let enrolment: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM faces WHERE id = ?1 AND student_id = ?2)",
            params![face_id, student_id],
            |row| row.get(0),
        )
        .unwrap_or(false);
    conn.execute(
        "DELETE FROM face_references WHERE student_id = ?1 AND face_id = ?2",
        params![student_id, face_id],
    )?;
    if enrolment {
        conn.execute(
            "DELETE FROM faces WHERE id = ?1 AND student_id = ?2",
            params![face_id, student_id],
        )?;
    }
    Ok(())
}

/// Removes biometrics for one child without touching any tag or count.
pub fn forget_face_data(conn: &Connection, student_id: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE photo_tags SET face_id = NULL, source = ?2
         WHERE student_id = ?1 AND face_id IS NOT NULL",
        params![student_id, WAS_FACE],
    )?;
    tx.execute(
        "UPDATE photo_tags SET face_id = NULL, source = ?2
         WHERE face_id IN (SELECT id FROM faces WHERE matched_student_id = ?1)",
        params![student_id, WAS_FACE],
    )?;
    tx.execute(
        "DELETE FROM face_references WHERE student_id = ?1",
        params![student_id],
    )?;
    tx.execute(
        "DELETE FROM faces WHERE student_id = ?1",
        params![student_id],
    )?;
    tx.execute(
        "DELETE FROM faces WHERE photo_id IS NOT NULL AND matched_student_id = ?1",
        params![student_id],
    )?;
    tx.execute(
        "UPDATE students SET face_consent = 0 WHERE id = ?1",
        params![student_id],
    )?;
    tx.commit()
}

/// Removes the tags this feature wrote in an activity. Manual tags that the
/// backfill merely attached to a face stay as plain tags.
pub fn undo_face_tags(conn: &Connection, activity_id: i64) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let deleted = tx.execute(
        "DELETE FROM photo_tags
         WHERE source IN (?2, ?3) AND photo_id IN (
             SELECT id FROM photos WHERE activity_id = ?1
         )",
        params![activity_id, FACE_CHIP, REVIEW_QUEUE],
    )?;
    let detached = tx.execute(
        "UPDATE photo_tags SET face_id = NULL, source = 'manual'
         WHERE source = ?2 AND photo_id IN (
             SELECT id FROM photos WHERE activity_id = ?1
         )",
        params![activity_id, BACKFILL],
    )?;
    tx.execute(
        "DELETE FROM face_references WHERE face_id IN (
             SELECT id FROM faces WHERE photo_id IN (
                 SELECT id FROM photos WHERE activity_id = ?1
             )
         )",
        params![activity_id],
    )?;
    tx.commit()?;
    Ok((deleted + detached) as i64)
}

// --------------------------------------------------------------- semesters

pub fn orphan_activity_count(conn: &Connection) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM activities WHERE semester_id IS NULL",
        [],
        |row| row.get(0),
    )
}

/// Creates a semester and puts every activity that has none into it.
pub fn assign_orphan_activities(conn: &Connection, name: &str) -> Result<i64> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("INSERT INTO semesters (name) VALUES (?1)", params![name])?;
    let semester_id = tx.last_insert_rowid();
    tx.execute(
        "UPDATE activities SET semester_id = ?1 WHERE semester_id IS NULL",
        params![semester_id],
    )?;
    tx.commit()?;
    Ok(semester_id)
}

// ---------------------------------------------------------------- activities

/// Updates an activity, refusing an edit that would leave an affected
/// student's report breaking the rules. Selections follow the activity.
pub fn update_activity(
    conn: &Connection,
    id: i64,
    name: &str,
    description: Option<&str>,
    picture_path: Option<&str>,
    date: &str,
    semester_id: i64,
    category_id: Option<i64>,
) -> Result<(), String> {
    let old: Option<(Option<i64>, Option<i64>)> = conn
        .query_row(
            "SELECT semester_id, category_id FROM activities WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some((old_semester, old_category)) = old else {
        return Err("That activity no longer exists.".to_string());
    };

    let tx = conn.unchecked_transaction().map_err(|error| error.to_string())?;
    let changed = tx
        .execute(
            "UPDATE activities
             SET name = ?2, description = ?3, picture_path = ?4, date = ?5,
                 semester_id = ?6, category_id = ?7
             WHERE id = ?1",
            params![id, name, description, picture_path, date, semester_id, category_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("That activity no longer exists.".to_string());
    }

    crate::reports::guard_activity_change(&tx, id, old_semester, old_category, semester_id)?;

    tx.commit().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports;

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

    fn semester(conn: &Connection) -> i64 {
        conn.execute(
            "INSERT INTO semesters (name) VALUES ('Spring 2026')",
            [],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn category(conn: &Connection, name: &str) -> i64 {
        conn.query_row(
            "SELECT id FROM categories WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )
        .unwrap()
    }

    fn activity_in(
        conn: &Connection,
        name: &str,
        semester_id: i64,
        category_id: Option<i64>,
    ) -> i64 {
        create_activity(
            conn,
            name,
            None,
            None,
            "2026-09-01",
            semester_id,
            category_id,
        )
        .unwrap()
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

        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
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
        create_activity(&conn, "Old Trip", None, None, "2026-01-10", semester(&conn), None).unwrap();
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
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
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
    fn deleting_activity_removes_roster_and_unassigns_photos() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
        let photo = add_photo(&conn, activity, "assets/photos/1/a.jpg");
        tag(&conn, photo, ada);

        conn.execute("DELETE FROM activities WHERE id = ?1", params![activity])
            .unwrap();

        let roster: i64 = conn
            .query_row("SELECT COUNT(*) FROM roster", [], |row| row.get(0))
            .unwrap();
        let photo_activity: Option<i64> = conn
            .query_row(
                "SELECT activity_id FROM photos WHERE id = ?1",
                params![photo],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(roster, 0);
        assert_eq!(photo_activity, None);
    }

    #[test]
    fn one_photo_can_carry_several_tags() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let grace = add_student(&conn, "Grace", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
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
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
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

        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
        set_setting(&conn, "last_activity_id", &activity.to_string()).unwrap();
        assert_eq!(get_last_activity_id(&conn).unwrap(), Some(activity));
    }

    #[test]
    fn report_takes_two_activities_from_different_categories() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");
        let ib = category(&conn, "IB");
        let art = category(&conn, "Art");

        let poems = activity_in(&conn, "Poems", semester_id, Some(english));
        let inquiry = activity_in(&conn, "Inquiry", semester_id, Some(ib));
        let painting = activity_in(&conn, "Painting", semester_id, Some(art));
        let poems_photo = add_photo(&conn, poems, "/tmp/a.jpg");
        let inquiry_photo = add_photo(&conn, inquiry, "/tmp/b.jpg");
        let painting_photo = add_photo(&conn, painting, "/tmp/c.jpg");

        reports::select(&conn, student, poems_photo, false).unwrap();
        reports::select(&conn, student, inquiry_photo, false).unwrap();
        let error = reports::select(&conn, student, painting_photo, false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("two activities"), "{error}");
    }

    #[test]
    fn a_second_activity_from_the_same_category_is_refused() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");

        let poems = activity_in(&conn, "Poems", semester_id, Some(english));
        let reading = activity_in(&conn, "Reading", semester_id, Some(english));
        let poems_photo = add_photo(&conn, poems, "/tmp/a.jpg");
        let reading_photo = add_photo(&conn, reading, "/tmp/b.jpg");

        reports::select(&conn, student, poems_photo, false).unwrap();
        let error = reports::select(&conn, student, reading_photo, false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("different categories"), "{error}");
    }

    #[test]
    fn a_fourth_photo_needs_confirmation() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");
        let activity = activity_in(&conn, "Poems", semester_id, Some(english));
        let photos: Vec<i64> = (0..4)
            .map(|index| add_photo(&conn, activity, &format!("/tmp/{index}.jpg")))
            .collect();

        for photo in &photos[..3] {
            reports::select(&conn, student, *photo, false).unwrap();
        }
        assert_eq!(
            reports::select(&conn, student, photos[3], false)
                .unwrap_err()
                .to_string(),
            reports::OVER_LIMIT
        );
        reports::select(&conn, student, photos[3], true).unwrap();

        let selected: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_selections", [], |row| row.get(0))
            .unwrap();
        assert_eq!(selected, 4);
    }

    #[test]
    fn uncategorised_activities_cannot_join_a_report() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let activity = activity_in(&conn, "Seasonal", semester_id, None);
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");

        let error = reports::select(&conn, student, photo, false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no report category"), "{error}");
    }

    #[test]
    fn selection_changes_clear_the_done_tick() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");
        let activity = activity_in(&conn, "Poems", semester_id, Some(english));
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");

        conn.execute(
            "INSERT INTO report_done (student_id, semester_id) VALUES (?1, ?2)",
            params![student, semester_id],
        )
        .unwrap();

        reports::select(&conn, student, photo, false).unwrap();
        let done: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_done", [], |row| row.get(0))
            .unwrap();
        assert_eq!(done, 0);

        conn.execute(
            "INSERT INTO report_done (student_id, semester_id) VALUES (?1, ?2)",
            params![student, semester_id],
        )
        .unwrap();
        reports::unselect(&conn, student, photo).unwrap();
        let selections: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_selections", [], |row| row.get(0))
            .unwrap();
        assert_eq!(selections, 0);
        let done: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_done", [], |row| row.get(0))
            .unwrap();
        assert_eq!(done, 0);
    }

    #[test]
    fn deleting_a_photo_takes_its_report_selection_with_it() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");
        let activity = activity_in(&conn, "Poems", semester_id, Some(english));
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");
        reports::select(&conn, student, photo, false).unwrap();

        conn.execute("DELETE FROM photos WHERE id = ?1", params![photo])
            .unwrap();

        let selections: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_selections", [], |row| row.get(0))
            .unwrap();
        assert_eq!(selections, 0);
    }

    #[test]
    fn changing_a_category_is_refused_when_it_would_duplicate() {
        let conn = memory_db();
        let semester_id = semester(&conn);
        let student = add_student(&conn, "Ada", true);
        let english = category(&conn, "English");
        let ib = category(&conn, "IB");

        let poems = activity_in(&conn, "Poems", semester_id, Some(english));
        let inquiry = activity_in(&conn, "Inquiry", semester_id, Some(ib));
        let poems_photo = add_photo(&conn, poems, "/tmp/a.jpg");
        let inquiry_photo = add_photo(&conn, inquiry, "/tmp/b.jpg");
        reports::select(&conn, student, poems_photo, false).unwrap();
        reports::select(&conn, student, inquiry_photo, false).unwrap();

        let error = update_activity(
            &conn,
            inquiry,
            "Inquiry",
            None,
            None,
            "2026-09-02",
            semester_id,
            Some(english),
        )
        .unwrap_err();
        assert!(error.contains("Ada"), "{error}");
        assert!(error.contains("English"), "{error}");
    }

    #[test]
    fn migrates_an_older_photo_tags_table_before_indexing_it() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(
            "CREATE TABLE photo_tags (
                 photo_id   INTEGER NOT NULL,
                 student_id INTEGER NOT NULL,
                 PRIMARY KEY (photo_id, student_id)
             );
             PRAGMA user_version = 2;",
        )
        .unwrap();

        migrate(&conn).unwrap();

        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(photo_tags)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert!(columns.iter().any(|name| name == "face_id"));
        assert!(columns.iter().any(|name| name == "source"));
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let index: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_photo_tags_face')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(index);
    }

    #[test]
    fn migration_drops_the_stored_progress_columns() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE face_jobs (
                 activity_id     INTEGER PRIMARY KEY,
                 status          TEXT NOT NULL DEFAULT 'idle',
                 cursor_photo_id INTEGER NOT NULL DEFAULT 0,
                 total           INTEGER NOT NULL DEFAULT 0,
                 analysed        INTEGER NOT NULL DEFAULT 0,
                 message         TEXT,
                 updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
             );
             INSERT INTO face_jobs (activity_id, status, cursor_photo_id, total, analysed)
                 VALUES (7, 'done', 5, 9, 4);
             PRAGMA user_version = 3;",
        )
        .unwrap();

        migrate(&conn).unwrap();

        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(face_jobs)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert!(!columns.iter().any(|name| name == "total"));
        assert!(!columns.iter().any(|name| name == "analysed"));
        let (status, cursor): (String, i64) = conn
            .query_row(
                "SELECT status, cursor_photo_id FROM face_jobs WHERE activity_id = 7",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!((status.as_str(), cursor), ("done", 5));
    }

    #[test]
    fn face_matching_starts_off_and_has_its_tables() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let consent: i64 = conn
            .query_row(
                "SELECT face_consent FROM students WHERE id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(consent, 0);
        for table in ["faces", "face_references", "face_rejections", "face_jobs"] {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    params![table],
                    |row| row.get(0),
                )
                .unwrap();
            assert!(exists, "{table} is missing");
        }
    }

    fn add_face(
        conn: &Connection,
        photo: Option<i64>,
        student: Option<i64>,
        matched: Option<i64>,
        embedding: Option<&[f32]>,
    ) -> i64 {
        conn.execute(
            "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score,
             embedding, matched_student_id, model)
             VALUES (?1, ?2, 0.1, 0.1, 0.2, 0.2, 0.9, ?3, ?4, ?5)",
            params![
                photo,
                student,
                embedding.map(embedding_bytes),
                matched,
                crate::faces::MODEL_ID
            ],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn forgetting_face_data_keeps_every_tag_and_count() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
        let photo = add_photo(&conn, activity, "/tmp/a.jpg");
        set_photo_count(&conn, activity, ada, 4).unwrap();
        set_face_consent(&conn, ada, true).unwrap();
        let face = add_face(&conn, Some(photo), None, Some(ada), Some(&[1.0, 0.0]));
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
             VALUES (?1, ?2, ?3, ?4)",
            params![photo, ada, face, FACE_CHIP],
        )
        .unwrap();
        add_face_reference(&conn, ada, face).unwrap();

        forget_face_data(&conn, ada).unwrap();

        let tags: Vec<(i64, Option<i64>, String)> = conn
            .prepare("SELECT student_id, face_id, source FROM photo_tags")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert_eq!(tags, vec![(ada, None, WAS_FACE.to_string())]);
        assert_eq!(counts(&conn, activity), vec![(ada, 4)]);
        let faces: i64 = conn
            .query_row("SELECT COUNT(*) FROM faces", [], |row| row.get(0))
            .unwrap();
        let references: i64 = conn
            .query_row("SELECT COUNT(*) FROM face_references", [], |row| row.get(0))
            .unwrap();
        let consent: i64 = conn
            .query_row(
                "SELECT face_consent FROM students WHERE id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!((faces, references, consent), (0, 0, 0));
    }

    #[test]
    fn undoing_face_tags_removes_suggestions_but_keeps_manual_work() {
        let conn = memory_db();
        let ada = add_student(&conn, "Ada", true);
        let grace = add_student(&conn, "Grace", true);
        let activity = create_activity(&conn, "Trip", None, None, "2026-09-01", semester(&conn), None).unwrap();
        let first = add_photo(&conn, activity, "/tmp/a.jpg");
        let second = add_photo(&conn, activity, "/tmp/b.jpg");
        let third = add_photo(&conn, activity, "/tmp/c.jpg");
        let fourth = add_photo(&conn, activity, "/tmp/d.jpg");
        let face = add_face(&conn, Some(first), None, Some(ada), Some(&[1.0, 0.0]));
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
             VALUES (?1, ?2, ?3, 'face chip')",
            params![first, ada, face],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, source)
             VALUES (?1, ?2, 'review queue')",
            params![second, ada],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
             VALUES (?1, ?2, ?3, 'backfill')",
            params![third, ada, face],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, source)
             VALUES (?1, ?2, 'manual')",
            params![fourth, grace],
        )
        .unwrap();

        let changed = undo_face_tags(&conn, activity).unwrap();

        assert_eq!(changed, 3);
        let rows: Vec<(i64, i64, Option<i64>, String)> = conn
            .prepare("SELECT photo_id, student_id, face_id, source FROM photo_tags ORDER BY photo_id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                (third, ada, None, "manual".to_string()),
                (fourth, grace, None, "manual".to_string()),
            ]
        );
    }

    #[test]
    fn orphan_activities_are_assigned_to_a_first_semester() {
        let conn = memory_db();
        conn.execute(
            "INSERT INTO activities (name, date) VALUES ('Old trip', '2026-01-10')",
            [],
        )
        .unwrap();

        assert_eq!(orphan_activity_count(&conn).unwrap(), 1);
        let semester_id = assign_orphan_activities(&conn, "Fall 2026").unwrap();
        assert_eq!(orphan_activity_count(&conn).unwrap(), 0);

        let assigned: Option<i64> = conn
            .query_row("SELECT semester_id FROM activities", [], |row| row.get(0))
            .unwrap();
        assert_eq!(assigned, Some(semester_id));
    }

    #[test]
    fn migrating_v4_to_v5_makes_activity_id_nullable_enforces_unique_path_and_indexes_content_hash() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(
            "CREATE TABLE students (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 picture_path TEXT,
                 active INTEGER NOT NULL DEFAULT 1,
                 face_consent INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE semesters (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 start_date TEXT,
                 end_date TEXT
             );
             CREATE TABLE categories (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE,
                 position INTEGER NOT NULL
             );
             CREATE TABLE activities (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 description TEXT,
                 picture_path TEXT,
                 date TEXT NOT NULL,
                 semester_id INTEGER REFERENCES semesters(id),
                 category_id INTEGER REFERENCES categories(id)
             );
             CREATE TABLE photos (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 activity_id INTEGER NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
                 path TEXT NOT NULL,
                 face_state TEXT,
                 unreadable_reason TEXT,
                 analysed_model TEXT,
                 UNIQUE (activity_id, path)
             );
             PRAGMA user_version = 4;",
        )
        .unwrap();

        conn.execute("INSERT INTO students (name) VALUES ('Ada')", []).unwrap();
        conn.execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", []).unwrap();
        let sem = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO activities (name, date, semester_id) VALUES ('Trip', '2026-09-01', ?1)",
            params![sem],
        )
        .unwrap();
        let act = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO photos (activity_id, path, face_state) VALUES (?1, 'assets/photos/1/a.jpg', 'done')",
            params![act],
        )
        .unwrap();
        let photo_id = conn.last_insert_rowid();

        assert!(needs_migration(&conn).unwrap());
        migrate(&conn).unwrap();
        // Idempotent on second run.
        assert!(!needs_migration(&conn).unwrap());
        migrate(&conn).unwrap();

        // Foreign keys intact.
        let fk_issues: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk_issues, 0);

        // Unassigned photo (NULL activity_id) and content_hash work.
        conn.execute(
            "INSERT INTO photos (activity_id, path, content_hash) VALUES (NULL, 'assets/photos/2/u.jpg', 'deadbeef')",
            [],
        )
        .unwrap();

        // Unique path constraint rejects duplicate path even in another activity or NULL.
        let dup = conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (NULL, 'assets/photos/1/a.jpg')",
            [],
        );
        assert!(dup.is_err());

        // idx_photos_content_hash index exists.
        let has_index: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'idx_photos_content_hash')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(has_index);

        // Deleting activity sets photos.activity_id to NULL rather than deleting the row.
        conn.execute("DELETE FROM activities WHERE id = ?1", params![act])
            .unwrap();
        let remaining_act: Option<i64> = conn
            .query_row(
                "SELECT activity_id FROM photos WHERE id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remaining_act, None);
    }

    #[test]
    fn migrating_v4_with_shared_external_photo_paths_preserves_all_rows_and_fks() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(
            "CREATE TABLE students (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 picture_path TEXT,
                 active INTEGER NOT NULL DEFAULT 1,
                 face_consent INTEGER NOT NULL DEFAULT 0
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
                 path TEXT NOT NULL,
                 face_state TEXT,
                 unreadable_reason TEXT,
                 analysed_model TEXT,
                 UNIQUE (activity_id, path)
             );
             CREATE TABLE faces (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 photo_id INTEGER REFERENCES photos(id) ON DELETE CASCADE,
                 student_id INTEGER REFERENCES students(id) ON DELETE CASCADE,
                 box_x REAL NOT NULL,
                 box_y REAL NOT NULL,
                 box_w REAL NOT NULL,
                 box_h REAL NOT NULL,
                 score REAL NOT NULL,
                 embedding BLOB,
                 matched_student_id INTEGER REFERENCES students(id) ON DELETE SET NULL,
                 source_path TEXT,
                 model TEXT NOT NULL,
                 dismissed INTEGER NOT NULL DEFAULT 0,
                 created_at TEXT NOT NULL DEFAULT (datetime('now')),
                 CHECK ((photo_id IS NULL) <> (student_id IS NULL))
             );
             CREATE TABLE photo_tags (
                 photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 face_id INTEGER REFERENCES faces(id) ON DELETE SET NULL,
                 source TEXT NOT NULL DEFAULT 'manual',
                 PRIMARY KEY (photo_id, student_id)
             );
             CREATE TABLE face_references (
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 face_id INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
                 added_at TEXT NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (student_id, face_id)
             );
             CREATE TABLE face_rejections (
                 face_id INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 PRIMARY KEY (face_id, student_id)
             );
             CREATE TABLE report_selections (
                 student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
                 photo_id INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                 PRIMARY KEY (student_id, photo_id)
             );
             PRAGMA user_version = 4;",
        )
        .unwrap();

        let ada = add_student(&conn, "Ada", true);
        let ben = add_student(&conn, "Ben", true);
        conn.execute("INSERT INTO activities (name, date) VALUES ('A', '2026-01-01')", []).unwrap();
        let a1 = conn.last_insert_rowid();
        conn.execute("INSERT INTO activities (name, date) VALUES ('B', '2026-01-02')", []).unwrap();
        let a2 = conn.last_insert_rowid();
        let p1 = add_photo(&conn, a1, "/tmp/shared.jpg");
        let p2 = add_photo(&conn, a2, "/tmp/shared.jpg");
        tag(&conn, p1, ada);
        tag(&conn, p2, ada);
        conn.execute("INSERT INTO report_selections (student_id, photo_id) VALUES (?1, ?2)", params![ada, p1]).unwrap();
        conn.execute("INSERT INTO report_selections (student_id, photo_id) VALUES (?1, ?2)", params![ada, p2]).unwrap();
        conn.execute(
            "INSERT INTO faces (photo_id, box_x, box_y, box_w, box_h, score, model)
             VALUES (?1, 0.1, 0.1, 0.2, 0.2, 0.9, 'm1')",
            params![p2],
        )
        .unwrap();
        let f2 = conn.last_insert_rowid();
        conn.execute("INSERT INTO face_references (student_id, face_id) VALUES (?1, ?2)", params![ada, f2]).unwrap();
        conn.execute("INSERT INTO face_rejections (face_id, student_id) VALUES (?1, ?2)", params![f2, ben]).unwrap();

        migrate(&conn).unwrap();

        let photo_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        let tag_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM photo_tags", [], |row| row.get(0))
            .unwrap();
        let selection_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM report_selections", [], |row| row.get(0))
            .unwrap();
        let ref_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM face_references", [], |row| row.get(0))
            .unwrap();
        let rej_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM face_rejections", [], |row| row.get(0))
            .unwrap();
        let fk_issues: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(photo_count, 2);
        assert_eq!(tag_count, 2);
        assert_eq!(selection_count, 2);
        assert_eq!(ref_count, 1);
        assert_eq!(rej_count, 1);
        assert_eq!(fk_issues, 0);

        // Vault-relative paths must still be globally unique.
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/100/a.jpg')",
            params![a1],
        )
        .unwrap();
        let dup_vault_path = conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/100/a.jpg')",
            params![a2],
        );
        assert!(dup_vault_path.is_err());
    }
}
