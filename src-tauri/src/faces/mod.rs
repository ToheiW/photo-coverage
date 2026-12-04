pub mod engine;
pub mod geometry;

use crate::db;
use crate::models::{
    FaceActivity, FaceBox, FaceCandidate, FaceJob, FaceQueueItem, FaceReferenceItem,
    ReferenceGallery,
    FaceSuggestion,
};
use engine::{AnalysedPhoto, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

/// Everything that decides when a suggestion is "clear" lives here, so the
/// floor and margin chosen on the evaluation report can be re-tuned in one
/// place as the tagged archive grows.
pub const FLOOR: f32 = 0.60;
pub const MARGIN: f32 = 0.30;

const DETECT_SIDE: u32 = 640;
const DETECT_SCORE: f32 = 0.6;
const DETECT_NMS: f32 = 0.3;
const MAX_SIDE: u32 = 1600;
const MAX_FACES: usize = 20;
const IOU_MATCH: f32 = 0.5;
pub const GALLERY_CAP: i64 = 20;
pub const DUPLICATE_SIMILARITY: f32 = 0.97;
const MIN_REF_WIDTH: f32 = 80.0;
const MIN_REF_SCORE: f32 = 0.80;
const MIN_REF_SHARPNESS: f32 = 40.0;

pub const MODEL_ID: &str = "yunet-2023mar+sface-2021dec-1";
pub const FACE_CHIP: &str = "face chip";
pub const REVIEW_QUEUE: &str = "review queue";
pub const BACKFILL: &str = "backfill";
pub const WAS_FACE: &str = "was a face tag";

const TEMPLATE: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

const RUNNING: u8 = 0;
const PAUSED: u8 = 1;
const CANCELLED: u8 = 2;

#[derive(Clone)]
struct VaultPaths {
    vault_root: PathBuf,
    db_path: PathBuf,
}

struct WorkerEntry {
    control: Arc<AtomicU8>,
    handle: Option<std::thread::JoinHandle<()>>,
}

pub struct FaceRuntime {
    vault: Mutex<Option<VaultPaths>>,
    models_dir: PathBuf,
    cache_dir: PathBuf,
    engine: Mutex<Option<Engine>>,
    workers: Mutex<HashMap<i64, WorkerEntry>>,
}

impl FaceRuntime {
    pub fn new(
        vault_root: Option<PathBuf>,
        db_path: Option<PathBuf>,
        models_dir: PathBuf,
        cache_dir: PathBuf,
    ) -> Self {
        let vault = match (vault_root, db_path) {
            (Some(vault_root), Some(db_path)) => Some(VaultPaths {
                vault_root,
                db_path,
            }),
            _ => None,
        };
        Self {
            vault: Mutex::new(vault),
            models_dir,
            cache_dir,
            engine: Mutex::new(None),
            workers: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_vault(&self, vault_root: PathBuf, db_path: PathBuf) {
        if let Ok(mut guard) = self.vault.lock() {
            *guard = Some(VaultPaths {
                vault_root,
                db_path,
            });
        }
    }

    pub fn clear_vault(&self) {
        if let Ok(mut guard) = self.vault.lock() {
            *guard = None;
        }
    }

    fn vault_paths(&self) -> Result<VaultPaths, String> {
        self.vault
            .lock()
            .map_err(|_| "The face runtime lock is poisoned.".to_string())?
            .clone()
            .ok_or_else(|| "No Vault is open.".to_string())
    }

    /// Cancels and joins one activity's running Analysis job worker, if any.
    pub fn stop_worker(&self, activity_id: i64) {
        let handle = {
            let Ok(mut workers) = self.workers.lock() else {
                return;
            };
            workers.remove(&activity_id).and_then(|mut entry| {
                entry.control.store(CANCELLED, Ordering::SeqCst);
                entry.handle.take()
            })
        };
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    /// Cancels and joins every running Analysis job worker so switching Vaults
    /// or restoring a Backup never races with a background worker.
    pub fn stop_all_workers(&self) {
        let handles: Vec<std::thread::JoinHandle<()>> = {
            let Ok(mut workers) = self.workers.lock() else {
                return;
            };
            workers
                .drain()
                .filter_map(|(_, mut entry)| {
                    entry.control.store(CANCELLED, Ordering::SeqCst);
                    entry.handle.take()
                })
                .collect()
        };
        for handle in handles {
            let _ = handle.join();
        }
    }

    fn with_engine<T>(&self, work: impl FnOnce(&mut Engine) -> Result<T, String>) -> Result<T, String> {
        let mut guard = self
            .engine
            .lock()
            .map_err(|_| "The face engine lock is poisoned.".to_string())?;
        if guard.is_none() {
            *guard = Some(Engine::new(&self.models_dir)?);
        }
        work(guard.as_mut().expect("engine was just created"))
    }

    fn worker(&self, activity_id: i64) -> Option<Arc<AtomicU8>> {
        self.workers
            .lock()
            .ok()
            .and_then(|workers| workers.get(&activity_id).map(|entry| entry.control.clone()))
    }
}

/// Release builds read the bundled copy; a development build falls back to the
/// evaluation folder so the app can run without a packaging step.
pub fn resolve_models_dir(app: &AppHandle) -> PathBuf {
    if let Ok(resource) = app.path().resource_dir() {
        let dir = resource.join("models");
        if dir.join("yunet.onnx").is_file() {
            return dir;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools/face-eval/models")
}

fn open_worker_db(path: &Path) -> Result<Connection, String> {
    let conn = db::connect(path).map_err(|error| format!("Could not open the database: {error}"))?;
    conn.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(|error| format!("Could not prepare the database: {error}"))?;
    Ok(conn)
}

pub fn start_job(app: &AppHandle, activity_id: i64) -> Result<FaceJob, String> {
    let runtime = app.state::<FaceRuntime>();
    let paths = runtime.vault_paths()?;
    let conn = open_worker_db(&paths.db_path)?;

    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !exists {
        return Err("That activity no longer exists.".to_string());
    }

    db::ensure_face_job(&conn, activity_id).map_err(|error| error.to_string())?;
    let consented = db::consented_count(&conn, activity_id).map_err(|error| error.to_string())?;
    if consented == 0 {
        return load_job(&conn, activity_id);
    }

    // Progress is derived from the cursor and the photos on record (ADR 0006),
    // so a finished job restarts when photos arrived after it stopped.
    let current = load_job(&conn, activity_id)?;
    if current.status == "running" {
        return Ok(current);
    }
    if current.status == "done" && current.total <= current.analysed {
        return Ok(current);
    }

    db::set_face_job_status(&conn, activity_id, "running", None)
        .map_err(|error| error.to_string())?;

    let flag = Arc::new(AtomicU8::new(RUNNING));
    let handle_app = app.clone();
    let flag_for_thread = flag.clone();
    let join_handle =
        std::thread::spawn(move || run_worker(handle_app, activity_id, flag_for_thread, paths));
    if let Ok(mut workers) = runtime.workers.lock() {
        workers.insert(
            activity_id,
            WorkerEntry {
                control: flag,
                handle: Some(join_handle),
            },
        );
    }

    load_job(&conn, activity_id)
}

pub fn pause_job(app: &AppHandle, activity_id: i64) -> Result<FaceJob, String> {
    let runtime = app.state::<FaceRuntime>();
    if let Some(flag) = runtime.worker(activity_id) {
        flag.store(PAUSED, Ordering::SeqCst);
    }
    let paths = runtime.vault_paths()?;
    let conn = open_worker_db(&paths.db_path)?;
    db::set_face_job_status(&conn, activity_id, "paused", None)
        .map_err(|error| error.to_string())?;
    load_job(&conn, activity_id)
}

pub fn cancel_job(app: &AppHandle, activity_id: i64) -> Result<FaceJob, String> {
    let runtime = app.state::<FaceRuntime>();
    if let Some(flag) = runtime.worker(activity_id) {
        flag.store(CANCELLED, Ordering::SeqCst);
    }
    let paths = runtime.vault_paths()?;
    let conn = open_worker_db(&paths.db_path)?;
    db::set_face_job_status(&conn, activity_id, "cancelled", None)
        .map_err(|error| error.to_string())?;
    load_job(&conn, activity_id)
}

pub fn retry_unreadable(app: &AppHandle, activity_id: i64) -> Result<FaceJob, String> {
    let runtime = app.state::<FaceRuntime>();
    let paths = runtime.vault_paths()?;
    let conn = open_worker_db(&paths.db_path)?;
    conn.execute(
        "UPDATE photos SET face_state = NULL, unreadable_reason = NULL
         WHERE activity_id = ?1 AND face_state = 'unreadable'",
        params![activity_id],
    )
    .map_err(|error| error.to_string())?;
    db::reset_face_job(&conn, activity_id).map_err(|error| error.to_string())?;
    drop(conn);
    start_job(app, activity_id)
}

pub fn analyse_for_enrolment(
    app: &AppHandle,
    path: &Path,
) -> Result<engine::AnalysedPhoto, String> {
    let runtime = app.state::<FaceRuntime>();
    runtime.with_engine(|engine| engine.analyse(path, &runtime.cache_dir))
}

/// The largest face that is sharp enough and straight-on enough to become an
/// enrolment reference.
pub fn enrolment_face(photo: &engine::AnalysedPhoto) -> Option<&engine::DetectedFace> {
    photo
        .faces
        .iter()
        .filter(|face| {
            face.frontal
                && face.w >= MIN_REF_WIDTH
                && face.score >= MIN_REF_SCORE
                && face.sharpness >= MIN_REF_SHARPNESS
        })
        .max_by(|left, right| (left.w * left.h).total_cmp(&(right.w * right.h)))
}

/// Reads one child's face-consent flag, refusing when the child is gone.
/// Every face path that needs the flag goes through here.
fn consent(conn: &Connection, student_id: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT face_consent FROM students WHERE id = ?1",
        params![student_id],
        |row| Ok(row.get::<_, i64>(0)? != 0),
    )
    .optional()
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "That student no longer exists.".to_string())
}

pub fn reference_gallery(
    conn: &Connection,
    student_id: i64,
    vault_root: Option<&Path>,
) -> Result<ReferenceGallery, String> {
    let consented = consent(conn, student_id)?;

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
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![student_id], |row| {
            let photo_path: Option<String> = row.get(7)?;
            let source_path: Option<String> = row.get(2)?;
            let stored = photo_path.clone().or(source_path);
            let path = match (vault_root, stored) {
                (Some(root), Some(value)) => {
                    Some(crate::vault::resolve_path(root, &value).to_string_lossy().into_owned())
                }
                (_, other) => other,
            };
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
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;

    Ok(ReferenceGallery {
        consent: consented,
        reference_count: rows.len() as i64,
        references: rows,
        floor: FLOOR,
    })
}

/// Enabling resets every analysis pass so the new gallery is searched again;
/// disabling forgets the biometrics but keeps every tag and count the teacher
/// typed.
pub fn set_consent(
    conn: &Connection,
    student_id: i64,
    enabled: bool,
    vault_root: Option<&Path>,
) -> Result<ReferenceGallery, String> {
    let current = consent(conn, student_id)?;
    db::set_face_consent(conn, student_id, enabled).map_err(|error| error.to_string())?;
    if enabled && !current {
        db::reset_all_analysis(conn).map_err(|error| error.to_string())?;
    }
    if !enabled && current {
        return forget_data(conn, student_id, vault_root);
    }
    reference_gallery(conn, student_id, vault_root)
}

/// The whole enrolment workflow, on a worker connection so inference never
/// holds the shared database lock.
pub fn enrol(app: &AppHandle, student_id: i64, path: &str) -> Result<ReferenceGallery, String> {
    let runtime = app.state::<FaceRuntime>();
    let paths = runtime.vault_paths()?;
    let conn = open_worker_db(&paths.db_path)?;

    if !consent(&conn, student_id)? {
        return Err("Turn on face matching for this child first.".to_string());
    }
    let resolved = crate::vault::resolve_path(&paths.vault_root, path);
    if !resolved.is_file() {
        return Err("That picture is no longer there.".to_string());
    }

    let photo = analyse_for_enrolment(app, &resolved)?;
    if photo.width == 0 || photo.height == 0 {
        return Err("That picture has no pixels.".to_string());
    }
    let Some(face) = enrolment_face(&photo) else {
        return Err(
            "No clear, straight-on face was found in that picture. Try another one.".to_string(),
        );
    };
    let x = (face.x / photo.width as f32).clamp(0.0, 1.0);
    let y = (face.y / photo.height as f32).clamp(0.0, 1.0);
    let w = (face.w / photo.width as f32).clamp(0.0, 1.0 - x);
    let h = (face.h / photo.height as f32).clamp(0.0, 1.0 - y);

    store_enrolment_face(
        &conn,
        &paths.vault_root,
        student_id,
        (x, y, w, h),
        face.score,
        &face.embedding,
        &resolved,
    )?;
    reference_gallery(&conn, student_id, Some(&paths.vault_root))
}

pub fn remove_reference(
    conn: &Connection,
    student_id: i64,
    face_id: i64,
    vault_root: Option<&Path>,
) -> Result<ReferenceGallery, String> {
    let enrolment_source: Option<String> = conn
        .query_row(
            "SELECT source_path FROM faces WHERE id = ?1 AND student_id = ?2",
            params![face_id, student_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .flatten();

    db::remove_face_reference(conn, student_id, face_id).map_err(|error| error.to_string())?;

    if let (Some(root), Some(stored)) = (vault_root, enrolment_source) {
        crate::vault::media::remove_managed_media(root, &stored);
    }

    reference_gallery(conn, student_id, vault_root)
}

pub fn forget_data(
    conn: &Connection,
    student_id: i64,
    vault_root: Option<&Path>,
) -> Result<ReferenceGallery, String> {
    let enrolment_sources: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT source_path FROM faces WHERE student_id = ?1 AND source_path IS NOT NULL")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![student_id], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    db::forget_face_data(conn, student_id).map_err(|error| error.to_string())?;

    if let Some(root) = vault_root {
        for stored in enrolment_sources {
            crate::vault::media::remove_managed_media(root, &stored);
        }
    }

    reference_gallery(conn, student_id, vault_root)
}

pub fn store_enrolment_face(
    conn: &Connection,
    vault_root: &Path,
    student_id: i64,
    box_: (f32, f32, f32, f32),
    score: f32,
    embedding: &[f32],
    source: &Path,
) -> Result<Option<i64>, String> {
    let (x, y, w, h) = box_;
    let tx = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO faces (photo_id, student_id, box_x, box_y, box_w, box_h, score,
         embedding, source_path, model)
         VALUES (NULL, ?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8)",
        params![
            student_id,
            x,
            y,
            w,
            h,
            score,
            db::embedding_bytes(embedding),
            MODEL_ID
        ],
    )
    .map_err(|error| error.to_string())?;
    let face_id = tx.last_insert_rowid();

    let rel_path = crate::vault::media::copy_managed_media(
        vault_root,
        crate::vault::media::MediaKind::Enrolment,
        face_id,
        source,
    )?;

    let db_result = (|| -> Result<(), String> {
        tx.execute(
            "UPDATE faces SET source_path = ?1 WHERE id = ?2",
            params![&rel_path, face_id],
        )
        .map_err(|error| error.to_string())?;
        db::add_face_reference(&tx, student_id, face_id).map_err(|error| error.to_string())?;
        Ok(())
    })();

    if let Err(error) = db_result {
        crate::vault::media::remove_managed_media(vault_root, &rel_path);
        return Err(error);
    }

    if let Err(error) = tx.commit() {
        crate::vault::media::remove_managed_media(vault_root, &rel_path);
        return Err(error.to_string());
    }

    let added: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM face_references
             WHERE student_id = ?1 AND face_id = ?2)",
            params![student_id, face_id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .map_err(|error| error.to_string())?;

    if added {
        db::reset_all_analysis(conn).map_err(|error| error.to_string())?;
        Ok(Some(face_id))
    } else {
        conn.execute(
            "DELETE FROM faces WHERE id = ?1 AND photo_id IS NULL",
            params![face_id],
        )
        .map_err(|error| error.to_string())?;
        crate::vault::media::remove_managed_media(vault_root, &rel_path);
        Ok(None)
    }
}

#[cfg(test)]
fn store(
    conn: &Connection,
    student_id: i64,
    box_: (f32, f32, f32, f32),
    score: f32,
    embedding: &[f32],
    source_path: &str,
) -> Result<(), String> {
    let (x, y, w, h) = box_;
    let tx = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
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
            score,
            db::embedding_bytes(embedding),
            source_path,
            MODEL_ID
        ],
    )
    .map_err(|error| error.to_string())?;
    let face_id = tx.last_insert_rowid();
    db::add_face_reference(&tx, student_id, face_id).map_err(|error| error.to_string())?;
    tx.commit().map_err(|error| error.to_string())?;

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
        .map_err(|error| error.to_string())?;
    if added {
        db::reset_all_analysis(conn).map_err(|error| error.to_string())?;
    } else {
        // The gallery already knows this face, so the row we just inserted
        // would only be dead weight.
        conn.execute(
            "DELETE FROM faces WHERE id = ?1 AND photo_id IS NULL",
            params![face_id],
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn load_job(conn: &Connection, activity_id: i64) -> Result<FaceJob, String> {
    let row = db::face_job(conn, activity_id).map_err(|error| error.to_string())?;
    // Photos can be dropped into an activity after a job has finished. Count
    // what is there now, so "done" only means the cursor really covers them
    // and a job that finished before any photos existed starts again.
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM photos WHERE activity_id = ?1",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let analysed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM photos WHERE activity_id = ?1 AND id <= ?2",
            params![activity_id, row.cursor_photo_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let unreadable: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM photos WHERE activity_id = ?1 AND face_state = 'unreadable'",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let consented = db::consented_count(conn, activity_id).map_err(|error| error.to_string())?;
    let needs_rescan: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM photos
             WHERE activity_id = ?1 AND analysed_model IS NOT NULL AND analysed_model <> ?2)",
            params![activity_id, MODEL_ID],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    Ok(FaceJob {
        status: row.status,
        analysed,
        total,
        unreadable,
        message: row.message,
        consented_children: consented,
        needs_rescan,
    })
}

fn run_worker(app: AppHandle, activity_id: i64, control: Arc<AtomicU8>, paths: VaultPaths) {
    let runtime = app.state::<FaceRuntime>();
    let conn = match open_worker_db(&paths.db_path) {
        Ok(conn) => conn,
        Err(_) => {
            if let Ok(mut workers) = runtime.workers.lock() {
                workers.remove(&activity_id);
            }
            return;
        }
    };

    if let Err(error) = runtime.with_engine(|_| Ok(())) {
        let _ = db::set_face_job_status(&conn, activity_id, "failed", Some(&error));
        if let Ok(mut workers) = runtime.workers.lock() {
            if workers
                .get(&activity_id)
                .is_some_and(|current| Arc::ptr_eq(&current.control, &control))
            {
                workers.remove(&activity_id);
            }
        }
        return;
    }

    loop {
        match control.load(Ordering::SeqCst) {
            PAUSED => {
                let _ = db::set_face_job_status(&conn, activity_id, "paused", None);
                break;
            }
            CANCELLED => {
                let _ = db::set_face_job_status(&conn, activity_id, "cancelled", None);
                break;
            }
            _ => {}
        }

        let next: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT p.id, p.path, j.cursor_photo_id FROM photos p
                 JOIN face_jobs j ON j.activity_id = p.activity_id
                 WHERE p.activity_id = ?1 AND p.id > j.cursor_photo_id
                 ORDER BY p.id ASC LIMIT 1",
                params![activity_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .ok()
            .flatten();

        let Some((photo_id, path, prev_cursor)) = next else {
            let _ = db::set_face_job_status(&conn, activity_id, "done", None);
            break;
        };

        let resolved = crate::vault::resolve_path(&paths.vault_root, &path);
        let outcome = runtime.with_engine(|engine| engine.analyse(&resolved, &runtime.cache_dir));

        if let Err(error) = commit_worker_photo_result(
            &conn,
            activity_id,
            photo_id,
            prev_cursor,
            outcome.as_ref().map_err(|s| s.as_str()),
        ) {
            let _ = db::set_face_job_status(&conn, activity_id, "failed", Some(&error));
            break;
        }
    }

    if let Ok(mut workers) = runtime.workers.lock() {
        if workers
            .get(&activity_id)
            .is_some_and(|current| Arc::ptr_eq(&current.control, &control))
        {
            workers.remove(&activity_id);
        }
    }
}

/// Commits one analysed photo inside a single transaction while guarding
/// against concurrent photo moves/unassign/deletion and concurrent cursor
/// rewinds (ADR 0006).
fn commit_worker_photo_result(
    conn: &Connection,
    activity_id: i64,
    photo_id: i64,
    prev_cursor: i64,
    outcome: Result<&engine::AnalysedPhoto, &str>,
) -> Result<(), String> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|_| "The database was busy.".to_string())?;

    let still_in_activity: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM photos WHERE id = ?1 AND activity_id = ?2)",
            params![photo_id, activity_id],
            |row| row.get(0),
        )
        .unwrap_or(false);

    if still_in_activity {
        match outcome {
            Ok(photo) => {
                if let Err(error) = apply_analysis(&tx, activity_id, photo_id, photo) {
                    let _ = fix_orphans(&tx, activity_id);
                    let _ = tx.commit();
                    return Err(error);
                }
                let _ = tx.execute(
                    "UPDATE photos SET face_state = 'done', unreadable_reason = NULL,
                     analysed_model = ?2 WHERE id = ?1 AND activity_id = ?3",
                    params![photo_id, MODEL_ID, activity_id],
                );
            }
            Err(reason) => {
                let _ = tx.execute(
                    "UPDATE photos SET face_state = 'unreadable', unreadable_reason = ?2,
                     analysed_model = ?3 WHERE id = ?1 AND activity_id = ?4",
                    params![photo_id, reason, MODEL_ID, activity_id],
                );
            }
        }
    }

    let _ = tx.execute(
        "UPDATE face_jobs SET cursor_photo_id = ?2,
         status = 'running', message = NULL, updated_at = datetime('now')
         WHERE activity_id = ?1 AND cursor_photo_id = ?3",
        params![activity_id, photo_id, prev_cursor],
    );
    tx.commit()
        .map_err(|_| "The database was busy.".to_string())
}

/// Demotes any tag that lost its face during a failed write, so a partial
/// transaction never leaves a tag claiming evidence that is gone.
fn fix_orphans(conn: &Connection, activity_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE photo_tags SET face_id = NULL, source = ?2
         WHERE source IN (?3, ?4, ?5) AND face_id IS NULL AND photo_id IN (
             SELECT id FROM photos WHERE activity_id = ?1
         )",
        params![activity_id, WAS_FACE, FACE_CHIP, REVIEW_QUEUE, BACKFILL],
    )?;
    Ok(())
}

fn apply_analysis(
    conn: &Connection,
    activity_id: i64,
    photo_id: i64,
    photo: &AnalysedPhoto,
) -> Result<(), String> {
    if photo.width == 0 || photo.height == 0 {
        return Err("The photo has no pixels.".to_string());
    }

    let gallery = load_gallery(conn, activity_id)?;
    let tags: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT student_id FROM photo_tags WHERE photo_id = ?1")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![photo_id], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    let existing: Vec<(i64, f32, f32, f32, f32, bool)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, box_x, box_y, box_w, box_h, dismissed FROM faces
                 WHERE photo_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![photo_id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get::<_, i64>(5)? != 0,
                ))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    let backfill = if photo.faces.len() == 1 && tags.len() == 1 {
        let face = &photo.faces[0];
        let consented = student_consent(conn, tags[0])?;
        let good_box = face.w >= MIN_REF_WIDTH && face.score >= MIN_REF_SCORE;
        let good_face = face.frontal && face.sharpness >= MIN_REF_SHARPNESS;
        if consented && good_box && good_face {
            Some(tags[0])
        } else {
            None
        }
    } else {
        None
    };

    let mut used: Vec<i64> = Vec::new();
    for face in &photo.faces {
        let x = (face.x / photo.width as f32).clamp(0.0, 1.0);
        let y = (face.y / photo.height as f32).clamp(0.0, 1.0);
        let w = (face.w / photo.width as f32).clamp(0.0, 1.0 - x);
        let h = (face.h / photo.height as f32).clamp(0.0, 1.0 - y);

        let best = best_matches(&face.embedding, &gallery);
        let matched = best
            .first()
            .filter(|(_, score)| *score >= FLOOR)
            .map(|(student, _)| *student);
        let matched = if backfill.is_some() {
            backfill
        } else {
            matched
        };
        let store = matched.is_some();

        let mut overlap = existing
            .iter()
            .map(|row| {
                (
                    row.0,
                    geometry::iou((x, y, w, h), (row.1, row.2, row.3, row.4)),
                    row.5,
                )
            })
            .filter(|(_, score, _)| *score > IOU_MATCH)
            .collect::<Vec<_>>();
        overlap.sort_by(|a, b| b.1.total_cmp(&a.1));

        if let Some((face_id, _, dismissed)) = overlap.first().copied() {
            if dismissed {
                conn.execute(
                    "UPDATE faces SET box_x = ?2, box_y = ?3, box_w = ?4, box_h = ?5,
                     score = ?6, model = ?7 WHERE id = ?1",
                    params![face_id, x, y, w, h, face.score, MODEL_ID],
                )
                .map_err(|error| error.to_string())?;
                used.push(face_id);
            } else {
                conn.execute(
                    "UPDATE faces SET box_x = ?2, box_y = ?3, box_w = ?4, box_h = ?5,
                     score = ?6, embedding = ?7, matched_student_id = ?8, model = ?9
                     WHERE id = ?1",
                    params![
                        face_id,
                        x,
                        y,
                        w,
                        h,
                        face.score,
                        db::embedding_bytes(&face.embedding),
                        matched,
                        MODEL_ID
                    ],
                )
                .map_err(|error| error.to_string())?;
                used.push(face_id);
            }
        } else if store {
            conn.execute(
                "INSERT INTO faces (photo_id, box_x, box_y, box_w, box_h, score,
                 embedding, matched_student_id, model)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    photo_id,
                    x,
                    y,
                    w,
                    h,
                    face.score,
                    db::embedding_bytes(&face.embedding),
                    matched,
                    MODEL_ID
                ],
            )
            .map_err(|error| error.to_string())?;
            used.push(conn.last_insert_rowid());
        }
    }

    if let (Some(student_id), Some(face_id)) = (backfill, used.first().copied()) {
        conn.execute(
            "UPDATE photo_tags SET face_id = ?3, source = ?4
             WHERE photo_id = ?1 AND student_id = ?2",
            params![photo_id, student_id, face_id, BACKFILL],
        )
        .map_err(|error| error.to_string())?;
    }

    // Accepted tags and restored boxes rebuild the gallery here.
    let attached: Vec<(i64, i64)> = {
        let mut stmt = conn
            .prepare(
                "SELECT pt.student_id, pt.face_id FROM photo_tags pt
                 JOIN students s ON s.id = pt.student_id
                 WHERE pt.photo_id = ?1 AND pt.face_id IS NOT NULL AND s.face_consent = 1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![photo_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };
    for (student_id, face_id) in attached {
        db::add_face_reference(conn, student_id, face_id).map_err(|error| error.to_string())?;
    }

    let current: Vec<(i64, bool)> = {
        let mut stmt = conn
            .prepare("SELECT id, dismissed FROM faces WHERE photo_id = ?1")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![photo_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? != 0))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };
    for (face_id, dismissed) in current {
        if used.contains(&face_id) || dismissed {
            continue;
        }
        conn.execute(
            "UPDATE photo_tags SET face_id = NULL, source = ?2 WHERE face_id = ?1",
            params![face_id, WAS_FACE],
        )
        .map_err(|error| error.to_string())?;
        conn.execute("DELETE FROM faces WHERE id = ?1", params![face_id])
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}

fn student_consent(conn: &Connection, student_id: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM students WHERE id = ?1 AND face_consent = 1)",
        params![student_id],
        |row| row.get(0),
    )
    .map_err(|error| error.to_string())
}

fn load_gallery(conn: &Connection, activity_id: i64) -> Result<HashMap<i64, Vec<Vec<f32>>>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT fr.student_id, f.embedding
             FROM face_references fr
             JOIN faces f ON f.id = fr.face_id
             JOIN roster r ON r.student_id = fr.student_id AND r.activity_id = ?1
             JOIN students s ON s.id = fr.student_id
             WHERE s.face_consent = 1 AND f.embedding IS NOT NULL AND f.model = ?2",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![activity_id, MODEL_ID], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .map_err(|error| error.to_string())?;
    let mut gallery: HashMap<i64, Vec<Vec<f32>>> = HashMap::new();
    for row in rows {
        let (student_id, bytes) = row.map_err(|error| error.to_string())?;
        gallery
            .entry(student_id)
            .or_default()
            .push(db::embedding_values(&bytes));
    }
    Ok(gallery)
}

fn best_matches(embedding: &[f32], gallery: &HashMap<i64, Vec<Vec<f32>>>) -> Vec<(i64, f32)> {
    let mut scores = gallery
        .iter()
        .map(|(student_id, references)| {
            let best = references
                .iter()
                .map(|reference| geometry::cosine(embedding, reference))
                .fold(-1.0, f32::max);
            (*student_id, best)
        })
        .collect::<Vec<_>>();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores
}

pub fn activity_faces(conn: &Connection, activity_id: i64) -> Result<FaceActivity, String> {
    db::ensure_face_job(conn, activity_id).map_err(|error| error.to_string())?;
    let job = load_job(conn, activity_id)?;
    if job.consented_children == 0 {
        return Ok(FaceActivity {
            job,
            suggestions: Vec::new(),
            queue: Vec::new(),
        });
    }

    let names: HashMap<i64, String> = {
        let mut stmt = conn
            .prepare(
                "SELECT s.id, s.name FROM roster r JOIN students s ON s.id = r.student_id
                 WHERE r.activity_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![activity_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<HashMap<_, _>>>()
            .map_err(|error| error.to_string())?
    };
    let gallery = load_gallery(conn, activity_id)?;

    let gallery: HashMap<i64, Vec<Vec<f32>>> = gallery
        .into_iter()
        .filter(|(student_id, _)| names.contains_key(student_id))
        .collect();

    let mut tags: HashMap<i64, Vec<(i64, Option<i64>)>> = HashMap::new();
    let mut rejections: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT pt.photo_id, pt.student_id, pt.face_id
                 FROM photo_tags pt JOIN photos p ON p.id = pt.photo_id
                 WHERE p.activity_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![activity_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (photo_id, student_id, face_id) = row.map_err(|error| error.to_string())?;
            tags.entry(photo_id).or_default().push((student_id, face_id));
        }

        let mut stmt = conn
            .prepare(
                "SELECT r.face_id, r.student_id FROM face_rejections r
                 JOIN faces f ON f.id = r.face_id
                 JOIN photos p ON p.id = f.photo_id
                 WHERE p.activity_id = ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![activity_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (face_id, student_id) = row.map_err(|error| error.to_string())?;
            rejections.entry(face_id).or_default().push(student_id);
        }
    }

    let faces: Vec<(i64, i64, f32, f32, f32, f32, Vec<u8>)> = {
        let mut stmt = conn
            .prepare(
                "SELECT f.id, f.photo_id, f.box_x, f.box_y, f.box_w, f.box_h, f.embedding
                 FROM faces f JOIN photos p ON p.id = f.photo_id
                 WHERE p.activity_id = ?1 AND f.dismissed = 0
                   AND f.embedding IS NOT NULL AND f.model = ?2",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![activity_id, MODEL_ID], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };

    let mut suggestions = Vec::new();
    let mut queue = Vec::new();
    for (face_id, photo_id, x, y, w, h, bytes) in faces {
        let photo_tags = tags.get(&photo_id);
        if photo_tags
            .is_some_and(|rows| rows.iter().any(|(_, linked)| *linked == Some(face_id)))
        {
            continue;
        }
        let rejected = rejections.get(&face_id);
        let embedding = db::embedding_values(&bytes);
        let scored = best_matches(&embedding, &gallery)
            .into_iter()
            .filter(|(student_id, _)| {
                !rejected.is_some_and(|list| list.contains(student_id))
                    && !photo_tags
                        .is_some_and(|rows| rows.iter().any(|(tagged, _)| tagged == student_id))
            })
            .collect::<Vec<_>>();

        let Some((best_student, best_score)) = scored.first().copied() else {
            continue;
        };
        if best_score < FLOOR {
            continue;
        }
        let rival = scored.get(1).map(|(_, score)| *score).unwrap_or(0.0);
        if best_score - rival >= MARGIN {
            if let Some(name) = names.get(&best_student) {
                suggestions.push(FaceSuggestion {
                    face_id,
                    photo_id,
                    student_id: best_student,
                    name: name.clone(),
                    score: best_score,
                });
            }
        } else {
            let candidates = scored
                .into_iter()
                .filter(|(_, score)| *score >= FLOOR)
                .take(3)
                .filter_map(|(student_id, score)| {
                    names.get(&student_id).map(|name| FaceCandidate {
                        student_id,
                        name: name.clone(),
                        score,
                    })
                })
                .collect::<Vec<_>>();
            queue.push(FaceQueueItem {
                face_id,
                photo_id,
                box_: FaceBox { x, y, w, h },
                candidates,
            });
        }
    }

    suggestions.sort_by_key(|suggestion| (suggestion.photo_id, suggestion.face_id));
    queue.sort_by_key(|item| (item.photo_id, item.face_id));

    Ok(FaceActivity {
        job,
        suggestions,
        queue,
    })
}

/// Accepts one pairing, writes the ordinary tag with provenance, and teaches
/// the gallery. Nothing here touches the manual photo count.
pub fn accept_face(
    conn: &Connection,
    face_id: i64,
    student_id: i64,
    source: &str,
) -> Result<(), String> {
    let face: Option<(i64, Option<i64>)> = conn
        .query_row(
            "SELECT photo_id, matched_student_id FROM faces WHERE id = ?1",
            params![face_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some((photo_id, _)) = face else {
        return Err("That face is no longer there.".to_string());
    };
    if !student_consent(conn, student_id)? {
        return Err("That child has not opted in to face matching.".to_string());
    }
    let activity_id: Option<i64> = conn
        .query_row(
            "SELECT activity_id FROM photos WHERE id = ?1",
            params![photo_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let Some(activity_id) = activity_id else {
        return Err("Unassigned photos cannot be tagged until assigned to an activity.".to_string());
    };
    let on_roster: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM roster WHERE activity_id = ?1 AND student_id = ?2)",
            params![activity_id, student_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !on_roster {
        return Err("That child is not on this activity's roster.".to_string());
    }

    let source = match source {
        "chip" => FACE_CHIP,
        "queue" => REVIEW_QUEUE,
        _ => return Err("That is not a face suggestion.".to_string()),
    };

    let tx = conn.unchecked_transaction().map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(photo_id, student_id) DO UPDATE SET
             face_id = excluded.face_id, source = excluded.source",
        params![photo_id, student_id, face_id, source],
    )
    .map_err(|error| error.to_string())?;
    db::add_face_reference(&tx, student_id, face_id).map_err(|error| error.to_string())?;
    tx.commit().map_err(|error| error.to_string())
}

pub fn reject_face(conn: &Connection, face_id: i64, student_id: i64) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO face_rejections (face_id, student_id) VALUES (?1, ?2)",
        params![face_id, student_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn dismiss_face(conn: &Connection, face_id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE faces SET dismissed = 1, embedding = NULL, matched_student_id = NULL
         WHERE id = ?1 AND photo_id IS NOT NULL",
        params![face_id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn memory() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        db::migrate(&conn).unwrap();
        conn
    }

    fn setup(conn: &Connection) -> (i64, i64, i64, i64) {
        conn.execute("INSERT INTO semesters (name) VALUES ('S')", []).unwrap();
        let semester = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO activities (name, date, semester_id) VALUES ('Trip', '2026-09-01', ?1)",
            params![semester],
        )
        .unwrap();
        let activity = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO students (name, face_consent) VALUES ('Ada', 1)",
            [],
        )
        .unwrap();
        let ada = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO students (name, face_consent) VALUES ('Grace', 1)",
            [],
        )
        .unwrap();
        let grace = conn.last_insert_rowid();
        for student in [ada, grace] {
            conn.execute(
                "INSERT INTO roster (activity_id, student_id) VALUES (?1, ?2)",
                params![activity, student],
            )
            .unwrap();
        }
        let photo = {
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, '/tmp/a.jpg')",
                params![activity],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        (activity, photo, ada, grace)
    }

    fn reference(conn: &Connection, student: i64, embedding: &[f32]) {
        conn.execute(
            "INSERT INTO faces (student_id, box_x, box_y, box_w, box_h, score, embedding, model)
             VALUES (?1, 0.1, 0.1, 0.2, 0.2, 0.9, ?2, ?3)",
            params![
                student,
                db::embedding_bytes(embedding),
                MODEL_ID
            ],
        )
        .unwrap();
        let face = conn.last_insert_rowid();
        db::add_face_reference(conn, student, face).unwrap();
    }

    fn query_face(conn: &Connection, photo: i64, embedding: &[f32]) -> i64 {
        conn.execute(
            "INSERT INTO faces (photo_id, box_x, box_y, box_w, box_h, score, embedding, model)
             VALUES (?1, 0.2, 0.2, 0.2, 0.2, 0.9, ?2, ?3)",
            params![photo, db::embedding_bytes(embedding), MODEL_ID],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn clear_match_needs_the_floor_and_the_margin() {
        let conn = memory();
        let (activity, photo, ada, grace) = setup(&conn);
        reference(&conn, ada, &[1.0, 0.0]);
        reference(&conn, grace, &[0.0, 1.0]);

        let chip = query_face(&conn, photo, &[0.9, 0.1]);
        let queued = query_face(&conn, photo, &[0.7, 0.6]);

        let faces = activity_faces(&conn, activity).unwrap();
        assert_eq!(faces.job.consented_children, 2);
        assert_eq!(faces.suggestions.len(), 1);
        assert_eq!(faces.suggestions[0].face_id, chip);
        assert_eq!(faces.suggestions[0].student_id, ada);
        assert_eq!(faces.queue.len(), 1);
        assert_eq!(faces.queue[0].face_id, queued);
        assert_eq!(faces.queue[0].candidates.len(), 2);
    }

    #[test]
    fn accepting_teaches_the_gallery_and_rejecting_removes_a_candidate() {
        let conn = memory();
        let (activity, photo, ada, _grace) = setup(&conn);
        reference(&conn, ada, &[1.0, 0.0]);
        let face = query_face(&conn, photo, &[0.9, 0.1]);

        accept_face(&conn, face, ada, "chip").unwrap();
        let source: String = conn
            .query_row(
                "SELECT source FROM photo_tags WHERE photo_id = ?1 AND student_id = ?2",
                params![photo, ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(source, FACE_CHIP);
        let references: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM face_references WHERE student_id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert!(references >= 1);

        let faces = activity_faces(&conn, activity).unwrap();
        assert!(faces.suggestions.is_empty());
        assert!(faces.queue.is_empty());
    }

    #[test]
    fn a_job_that_finished_before_photos_arrived_reports_them_now() {
        use rusqlite::params;

        let conn = memory();
        conn.execute(
            "INSERT INTO activities (name, date) VALUES ('Craft', '2026-11-26')",
            [],
        )
        .unwrap();
        let activity = conn.last_insert_rowid();
        // The page was opened while the activity was still empty, so the job
        // finished without seeing anything.
        db::set_face_job_status(&conn, activity, "done", None).unwrap();
        for path in ["/tmp/a.heic", "/tmp/b.heic"] {
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![activity, path],
            )
            .unwrap();
        }

        let job = load_job(&conn, activity).unwrap();
        assert_eq!(job.status, "done");
        assert_eq!(job.total, 2);
        assert_eq!(job.analysed, 0);
    }

    #[test]
    fn a_job_is_done_only_when_the_cursor_covers_every_photo() {
        use rusqlite::params;

        let conn = memory();
        conn.execute(
            "INSERT INTO activities (name, date) VALUES ('Craft', '2026-11-26')",
            [],
        )
        .unwrap();
        let activity = conn.last_insert_rowid();
        let mut ids = Vec::new();
        for path in ["/tmp/a.heic", "/tmp/b.heic", "/tmp/c.heic"] {
            conn.execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![activity, path],
            )
            .unwrap();
            ids.push(conn.last_insert_rowid());
        }
        db::ensure_face_job(&conn, activity).unwrap();
        conn.execute(
            "UPDATE face_jobs SET status = 'done', cursor_photo_id = ?2 WHERE activity_id = ?1",
            params![activity, ids[2]],
        )
        .unwrap();

        let covered = load_job(&conn, activity).unwrap();
        assert_eq!((covered.total, covered.analysed), (3, 3));

        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
            params![activity, "/tmp/d.heic"],
        )
        .unwrap();
        let uncovered = load_job(&conn, activity).unwrap();
        assert_eq!((uncovered.total, uncovered.analysed), (4, 3));
    }

    fn mark_analysed(conn: &Connection, photo: i64, activity: i64) {
        conn.execute(
            "UPDATE photos SET face_state = 'done', analysed_model = ?2 WHERE id = ?1",
            params![photo, MODEL_ID],
        )
        .unwrap();
        conn.execute(
            "UPDATE face_jobs SET status = 'running', cursor_photo_id = ?2
             WHERE activity_id = ?1",
            params![activity, photo],
        )
        .unwrap();
    }

    fn analysis_mark(conn: &Connection, photo: i64) -> Option<String> {
        conn.query_row(
            "SELECT analysed_model FROM photos WHERE id = ?1",
            params![photo],
            |row| row.get(0),
        )
        .unwrap()
    }

    fn job_row(conn: &Connection, activity: i64) -> (String, i64) {
        conn.query_row(
            "SELECT status, cursor_photo_id FROM face_jobs WHERE activity_id = ?1",
            params![activity],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    }

    #[test]
    fn enabling_from_off_resets_analysis_but_enabling_again_does_not() {
        let conn = memory();
        let (activity, photo, ada, _grace) = setup(&conn);
        conn.execute(
            "UPDATE students SET face_consent = 0 WHERE id = ?1",
            params![ada],
        )
        .unwrap();
        db::ensure_face_job(&conn, activity).unwrap();
        mark_analysed(&conn, photo, activity);

        let gallery = set_consent(&conn, ada, true, None).unwrap();
        assert!(gallery.consent);
        assert_eq!(analysis_mark(&conn, photo), None);
        assert_eq!(job_row(&conn, activity), ("idle".to_string(), 0));

        mark_analysed(&conn, photo, activity);
        set_consent(&conn, ada, true, None).unwrap();
        assert_eq!(analysis_mark(&conn, photo), Some(MODEL_ID.to_string()));
        assert_eq!(job_row(&conn, activity), ("running".to_string(), photo));
    }

    #[test]
    fn disabling_forgets_biometrics_but_keeps_tags_and_counts() {
        let conn = memory();
        let (activity, photo, ada, _grace) = setup(&conn);

        reference(&conn, ada, &[1.0, 0.0]);
        let face = query_face(&conn, photo, &[1.0, 0.0]);
        conn.execute(
            "UPDATE faces SET matched_student_id = ?2 WHERE id = ?1",
            params![face, ada],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
             VALUES (?1, ?2, ?3, ?4)",
            params![photo, ada, face, FACE_CHIP],
        )
        .unwrap();
        db::set_photo_count(&conn, activity, ada, 2).unwrap();

        let gallery = set_consent(&conn, ada, false, None).unwrap();
        assert!(!gallery.consent);
        assert_eq!(gallery.reference_count, 0);

        let (face_id, source): (Option<i64>, String) = conn
            .query_row(
                "SELECT face_id, source FROM photo_tags
                 WHERE photo_id = ?1 AND student_id = ?2",
                params![photo, ada],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(face_id, None);
        assert_eq!(source, WAS_FACE);

        let faces: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM faces
                 WHERE student_id = ?1 OR matched_student_id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(faces, 0);

        let count: i64 = conn
            .query_row(
                "SELECT photo_count FROM roster WHERE activity_id = ?1 AND student_id = ?2",
                params![activity, ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn consent_for_a_missing_student_keeps_its_message() {
        let conn = memory();
        let error = match set_consent(&conn, 999, true, None) {
            Err(error) => error,
            Ok(_) => panic!("a missing student must be refused"),
        };
        assert_eq!(error, "That student no longer exists.");
    }

    #[test]
    fn a_new_reference_is_stored_and_resets_analysis() {
        let conn = memory();
        let (activity, photo, ada, _grace) = setup(&conn);
        db::ensure_face_job(&conn, activity).unwrap();
        mark_analysed(&conn, photo, activity);

        store(
            &conn,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.9,
            &[1.0, 0.0],
            "/tmp/ada.jpg",
        )
        .unwrap();

        let (source_path, model): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT source_path, model FROM faces WHERE student_id = ?1",
                params![ada],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(source_path.as_deref(), Some("/tmp/ada.jpg"));
        assert_eq!(model.as_deref(), Some(MODEL_ID));

        let references: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM face_references WHERE student_id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(references, 1);

        assert_eq!(analysis_mark(&conn, photo), None);
        assert_eq!(job_row(&conn, activity), ("idle".to_string(), 0));
    }

    #[test]
    fn a_near_duplicate_reference_adds_nothing_and_keeps_analysis() {
        let conn = memory();
        let (activity, photo, ada, _grace) = setup(&conn);
        reference(&conn, ada, &[1.0, 0.0]);
        db::ensure_face_job(&conn, activity).unwrap();
        mark_analysed(&conn, photo, activity);

        store(
            &conn,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.9,
            &[1.0, 0.0],
            "/tmp/ada.jpg",
        )
        .unwrap();

        let references: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM face_references WHERE student_id = ?1",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(references, 1);

        let enrolment_faces: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM faces
                 WHERE student_id = ?1 AND source_path IS NOT NULL",
                params![ada],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(enrolment_faces, 0);

        assert_eq!(analysis_mark(&conn, photo), Some(MODEL_ID.to_string()));
        assert_eq!(job_row(&conn, activity), ("running".to_string(), photo));
    }

    #[test]
    fn reference_gallery_resolves_vault_relative_paths() {
        let conn = memory();
        let (_activity, _photo, ada, _grace) = setup(&conn);
        store(
            &conn,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.9,
            &[1.0, 0.0],
            "assets/enrolments/1/ada.jpg",
        )
        .unwrap();

        let vault_root = Path::new("/Users/teacher/My Vault");
        let gallery = reference_gallery(&conn, ada, Some(vault_root)).unwrap();
        assert_eq!(gallery.references.len(), 1);
        assert_eq!(
            gallery.references[0].path.as_deref(),
            Some("/Users/teacher/My Vault/assets/enrolments/1/ada.jpg")
        );
        assert_eq!(gallery.references[0].file_name.as_deref(), Some("ada.jpg"));
    }

    #[test]
    fn managed_enrolment_face_copies_verifies_and_permanently_deletes_on_remove_and_forget() {
        use crate::vault::init_new_vault;
        use crate::vault::tests::FakeTrashAdapter;
        use std::fs;
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "checklist-enrol-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();
        let fake_trash = FakeTrashAdapter::new();

        let (activity, photo, ada, grace) = setup(&vault.conn);
        db::set_photo_count(&vault.conn, activity, ada, 3).unwrap();

        // Create external enrolment source files.
        let ext = root.join("Desktop");
        fs::create_dir_all(&ext).unwrap();
        let ada_ref1 = ext.join("ada-1.jpg");
        let ada_ref2 = ext.join("ada-2.jpg");
        let ada_dup = ext.join("ada-dup.jpg");
        let grace_ref = ext.join("grace-1.jpg");
        fs::write(&ada_ref1, b"ada-enrolment-one").unwrap();
        fs::write(&ada_ref2, b"ada-enrolment-two").unwrap();
        fs::write(&ada_dup, b"ada-enrolment-dup").unwrap();
        fs::write(&grace_ref, b"grace-enrolment-one").unwrap();

        // 1. Enrol Ada ref 1 -> copied into Vault, vault-relative path stored, original untouched.
        let face1 = store_enrolment_face(
            &vault.conn,
            &vault.root,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.95,
            &[1.0, 0.0],
            &ada_ref1,
        )
        .unwrap()
        .expect("new enrolment face should be inserted");
        let stored1: String = vault
            .conn
            .query_row(
                "SELECT source_path FROM faces WHERE id = ?1",
                params![face1],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored1, format!("assets/enrolments/{face1}/ada-1.jpg"));
        let abs1 = vault.resolve(&stored1);
        assert_eq!(fs::read(&abs1).unwrap(), b"ada-enrolment-one");
        assert!(ada_ref1.is_file(), "external original must stay untouched");

        // 2. Near-duplicate enrolment face is rejected and its temporary Vault copy is cleaned up.
        let dup_res = store_enrolment_face(
            &vault.conn,
            &vault.root,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.95,
            &[1.0, 0.0],
            &ada_dup,
        )
        .unwrap();
        assert_eq!(dup_res, None);
        let enrolments_dir = vault.root.join("assets/enrolments");
        assert_eq!(
            fs::read_dir(&enrolments_dir).unwrap().count(),
            1,
            "rejected near-duplicate enrolment must not leak a file in assets/enrolments"
        );

        // 3. Enrol Ada ref 2 (orthogonal embedding) and Grace ref 1.
        let face2 = store_enrolment_face(
            &vault.conn,
            &vault.root,
            ada,
            (0.1, 0.1, 0.2, 0.2),
            0.95,
            &[0.0, 1.0],
            &ada_ref2,
        )
        .unwrap()
        .expect("second distinct enrolment face should be inserted");
        let abs2 = vault.resolve(&format!("assets/enrolments/{face2}/ada-2.jpg"));
        assert!(abs2.is_file());

        let grace_face = store_enrolment_face(
            &vault.conn,
            &vault.root,
            grace,
            (0.1, 0.1, 0.2, 0.2),
            0.95,
            &[0.6, 0.8],
            &grace_ref,
        )
        .unwrap()
        .expect("grace enrolment face should be inserted");
        let abs_grace = vault.resolve(&format!("assets/enrolments/{grace_face}/grace-1.jpg"));
        assert!(abs_grace.is_file());

        // Add a face tag on an activity photo for Ada to confirm ADR 0004 preservation.
        let qf = query_face(&vault.conn, photo, &[1.0, 0.0]);
        vault
            .conn
            .execute(
                "UPDATE faces SET matched_student_id = ?2 WHERE id = ?1",
                params![qf, ada],
            )
            .unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photo_tags (photo_id, student_id, face_id, source)
                 VALUES (?1, ?2, ?3, ?4)",
                params![photo, ada, qf, FACE_CHIP],
            )
            .unwrap();

        // 4. Removing individual Enrolment face permanently deletes its Vault file (no Trash).
        let after_remove =
            remove_reference(&vault.conn, ada, face1, Some(&vault.root)).unwrap();
        assert_eq!(after_remove.reference_count, 1);
        assert!(!abs1.exists(), "removed enrolment face must be permanently deleted");
        assert!(abs2.is_file(), "other enrolment face must remain");
        assert!(ada_ref1.is_file(), "external original must remain untouched");
        assert!(
            fake_trash.paths().is_empty(),
            "FakeTrashAdapter must NOT be invoked for biometric deletion"
        );

        // 5. Forget face data permanently deletes remaining managed Enrolment face files,
        //    preserves routine tags (demoted to was_face) and manual Coverage, and leaves Grace untouched.
        let after_forget = forget_data(&vault.conn, ada, Some(&vault.root)).unwrap();
        assert!(!after_forget.consent);
        assert_eq!(after_forget.reference_count, 0);
        assert!(!abs2.exists(), "forget_face_data must permanently delete managed enrolment files");
        assert!(abs_grace.is_file(), "other students' enrolment files must remain intact");
        assert!(ada_ref2.is_file(), "external original must remain untouched");
        assert!(
            fake_trash.paths().is_empty(),
            "FakeTrashAdapter must NOT be invoked for Forget face data"
        );

        let (tag_face_id, tag_source): (Option<i64>, String) = vault
            .conn
            .query_row(
                "SELECT face_id, source FROM photo_tags WHERE photo_id = ?1 AND student_id = ?2",
                params![photo, ada],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(tag_face_id, None);
        assert_eq!(tag_source, WAS_FACE);

        let coverage_count: i64 = vault
            .conn
            .query_row(
                "SELECT photo_count FROM roster WHERE activity_id = ?1 AND student_id = ?2",
                params![activity, ada],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(coverage_count, 3);

        // 6. Disabling face consent also permanently deletes managed Enrolment face files.
        let after_disable = set_consent(&vault.conn, grace, false, Some(&vault.root)).unwrap();
        assert!(!after_disable.consent);
        assert!(!abs_grace.exists(), "disabling consent must permanently delete managed enrolment files");
        assert!(fake_trash.paths().is_empty());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn removing_activity_photo_reference_does_not_delete_the_activity_photo_file() {
        use crate::vault::init_new_vault;
        use std::fs;
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "checklist-photo-ref-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();
        let (_activity, photo, ada, _grace) = setup(&vault.conn);

        let photo_rel = format!("assets/photos/{photo}/class.jpg");
        let photo_abs = vault.resolve(&photo_rel);
        fs::create_dir_all(photo_abs.parent().unwrap()).unwrap();
        fs::write(&photo_abs, b"activity-photo-bytes").unwrap();
        vault
            .conn
            .execute(
                "UPDATE photos SET path = ?1 WHERE id = ?2",
                params![&photo_rel, photo],
            )
            .unwrap();

        let face = query_face(&vault.conn, photo, &[1.0, 0.0]);
        db::add_face_reference(&vault.conn, ada, face).unwrap();

        let gallery = remove_reference(&vault.conn, ada, face, Some(&vault.root)).unwrap();
        assert_eq!(gallery.reference_count, 0);
        assert!(
            photo_abs.is_file(),
            "removing a gallery reference from an activity photo must never delete the photo file"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn worker_commit_discards_stale_analysis_when_photo_moved_or_unassigned() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        db::migrate(&conn).unwrap();
        let (activity_a, photo_id, _ada, _grace) = setup(&conn);
        db::set_face_job_status(&conn, activity_a, "running", None).unwrap();

        // Simulate the photo being moved to Unassigned while inference was running.
        conn.execute(
            "UPDATE photos SET activity_id = NULL, face_state = NULL, unreadable_reason = NULL, analysed_model = NULL WHERE id = ?1",
            params![photo_id],
        )
        .unwrap();

        let analysed = engine::AnalysedPhoto {
            width: 800,
            height: 600,
            faces: vec![engine::DetectedFace {
                x: 100.0,
                y: 100.0,
                w: 120.0,
                h: 120.0,
                score: 0.95,
                sharpness: 80.0,
                frontal: true,
                embedding: vec![1.0, 0.0],
                landmarks: [[0.0; 2]; 5],
            }],
        };
        commit_worker_photo_result(&conn, activity_a, photo_id, 0, Ok(&analysed)).unwrap();

        let (face_state, face_count): (Option<String>, i64) = (
            conn.query_row(
                "SELECT face_state FROM photos WHERE id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .unwrap(),
            conn.query_row(
                "SELECT COUNT(*) FROM faces WHERE photo_id = ?1",
                params![photo_id],
                |row| row.get(0),
            )
            .unwrap(),
        );
        assert_eq!(face_state, None, "stale worker must not stamp face_state on a moved/Unassigned photo");
        assert_eq!(face_count, 0, "stale worker must not insert faces for a moved/Unassigned photo");
    }

    #[test]
    fn worker_commit_preserves_concurrent_cursor_rewind() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        db::migrate(&conn).unwrap();
        let (activity_b, p1, _ada, _grace) = setup(&conn);
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/2/b.jpg')",
            params![activity_b],
        )
        .unwrap();
        let p2 = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/3/c.jpg')",
            params![activity_b],
        )
        .unwrap();
        let p3 = conn.last_insert_rowid();

        // Worker picked p3 when cursor was at p2.
        db::set_face_job_status(&conn, activity_b, "running", None).unwrap();
        conn.execute(
            "UPDATE face_jobs SET cursor_photo_id = ?2 WHERE activity_id = ?1",
            params![activity_b, p2],
        )
        .unwrap();

        // Concurrently, p1 was moved into activity_b and cursor was rewound to p1 - 1.
        conn.execute(
            "UPDATE face_jobs SET cursor_photo_id = ?2 WHERE activity_id = ?1",
            params![activity_b, p1 - 1],
        )
        .unwrap();

        let analysed = engine::AnalysedPhoto {
            width: 800,
            height: 600,
            faces: vec![],
        };
        commit_worker_photo_result(&conn, activity_b, p3, p2, Ok(&analysed)).unwrap();

        let cursor: i64 = conn
            .query_row(
                "SELECT cursor_photo_id FROM face_jobs WHERE activity_id = ?1",
                params![activity_b],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(cursor, p1 - 1, "worker must not clobber a concurrent cursor rewind");
    }
}
