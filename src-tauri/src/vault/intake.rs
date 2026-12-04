use crate::vault::{sanitize_path_name, OpenedVault, TrashAdapter, ASSETS_DIR_NAME};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const IO_BUF_LEN: usize = 64 * 1024;

pub const SUPPORTED_IMAGE_EXTENSIONS: &[&str] =
    &["jpg", "jpeg", "png", "heic", "heif", "webp", "bmp", "gif"];

pub const PARTIAL_DOWNLOAD_EXTENSIONS: &[&str] = &["crdownload", "download", "part", "tmp"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntakeKind {
    Image,
    IgnoredNoise,
    NonImage,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectedInputs {
    pub images: Vec<PathBuf>,
    pub non_images_skipped: usize,
}

pub fn classify_filename(name: &str) -> IntakeKind {
    if name.is_empty() || name.starts_with('.') || name.starts_with("~$") {
        return IntakeKind::IgnoredNoise;
    }
    let Some(ext) = Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
    else {
        return IntakeKind::NonImage;
    };
    let lower = ext.to_ascii_lowercase();
    if PARTIAL_DOWNLOAD_EXTENSIONS.contains(&lower.as_str()) {
        return IntakeKind::IgnoredNoise;
    }
    if SUPPORTED_IMAGE_EXTENSIONS.contains(&lower.as_str()) {
        return IntakeKind::Image;
    }
    IntakeKind::NonImage
}

pub fn collect_intake_files(inputs: &[PathBuf]) -> CollectedInputs {
    let mut out = CollectedInputs::default();
    for input in inputs {
        collect_path(input, &mut out);
    }
    out
}

fn collect_path(path: &Path, out: &mut CollectedInputs) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return;
    }
    if file_type.is_file() {
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            return;
        };
        match classify_filename(name) {
            IntakeKind::Image => out.images.push(path.to_path_buf()),
            IntakeKind::NonImage => out.non_images_skipped += 1,
            IntakeKind::IgnoredNoise => {}
        }
        return;
    }
    if file_type.is_dir() {
        let Ok(read_dir) = fs::read_dir(path) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read_dir
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect();
        entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for child in entries {
            let Ok(child_meta) = fs::symlink_metadata(&child) else {
                continue;
            };
            let child_type = child_meta.file_type();
            if child_type.is_symlink() {
                continue;
            }
            if child_type.is_dir() {
                let ignored = child
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with('.') || name.starts_with("~$"));
                if !ignored {
                    collect_path(&child, out);
                }
            } else {
                collect_path(&child, out);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedImage {
    pub source: PathBuf,
    pub file_name: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreparedIntake {
    pub images: Vec<PreparedImage>,
    pub duplicates_skipped: usize,
    pub non_images_skipped: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub added: usize,
    pub duplicates_skipped: usize,
    pub non_images_skipped: usize,
    pub verified_originals: Vec<PathBuf>,
}

/// Wire payload returned to the frontend for both Activity and Inbox imports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    pub added: usize,
    pub duplicates_skipped: usize,
    pub non_images_skipped: usize,
    pub verified_originals: Vec<String>,
}

impl From<ImportSummary> for ImportOutcome {
    fn from(summary: ImportSummary) -> Self {
        Self {
            added: summary.added,
            duplicates_skipped: summary.duplicates_skipped,
            non_images_skipped: summary.non_images_skipped,
            verified_originals: summary
                .verified_originals
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
        }
    }
}

pub fn hash_file_blake3(path: &Path) -> Result<String, String> {
    hash_file_blake3_impl(path, false)
}

pub fn hash_file_blake3_allow_symlinks(path: &Path) -> Result<String, String> {
    hash_file_blake3_impl(path, true)
}

fn hash_file_blake3_impl(path: &Path, follow_symlinks: bool) -> Result<String, String> {
    let meta = if follow_symlinks {
        fs::metadata(path)
    } else {
        fs::symlink_metadata(path)
    }
    .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("Expected a regular file at {}", path.display()));
    }
    let mut file =
        File::open(path).map_err(|error| format!("Could not open {}: {error}", path.display()))?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; IO_BUF_LEN];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Copies `src` to `dst` while computing its BLAKE3 digest and verifies that
/// `dst` exists on disk with the exact byte length of `src`. Removes any
/// partial `dst` on failure. Rejects symlinks (for recursive intake / Inbox).
pub fn copy_and_verify(src: &Path, dst: &Path) -> Result<(u64, String), String> {
    copy_and_verify_impl(src, dst, false)
}

/// Like `copy_and_verify`, but follows symlinks to regular files (for explicit
/// single-file copies such as avatars, covers, Enrolment faces, and legacy migration).
pub fn copy_and_verify_allow_symlinks(src: &Path, dst: &Path) -> Result<(u64, String), String> {
    copy_and_verify_impl(src, dst, true)
}

fn copy_and_verify_impl(
    src: &Path,
    dst: &Path,
    follow_symlinks: bool,
) -> Result<(u64, String), String> {
    let src_meta = if follow_symlinks {
        fs::metadata(src)
    } else {
        fs::symlink_metadata(src)
    }
    .map_err(|error| format!("Could not inspect {}: {error}", src.display()))?;
    if !src_meta.file_type().is_file() {
        return Err(format!("Cannot copy non-regular file {}", src.display()));
    }
    let expected_len = src_meta.len();

    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create folder {}: {error}", parent.display()))?;
    }

    let copy_result = (|| -> Result<(u64, String), String> {
        let mut reader = File::open(src)
            .map_err(|error| format!("Could not open {}: {error}", src.display()))?;
        let mut writer = File::create(dst)
            .map_err(|error| format!("Could not create {}: {error}", dst.display()))?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = [0u8; IO_BUF_LEN];
        let mut written: u64 = 0;

        loop {
            let read = reader
                .read(&mut buf)
                .map_err(|error| format!("Could not read {}: {error}", src.display()))?;
            if read == 0 {
                break;
            }
            writer
                .write_all(&buf[..read])
                .map_err(|error| format!("Could not write {}: {error}", dst.display()))?;
            hasher.update(&buf[..read]);
            written += read as u64;
        }

        writer
            .flush()
            .map_err(|error| format!("Could not flush {}: {error}", dst.display()))?;
        drop(writer);

        let dst_meta = fs::metadata(dst)
            .map_err(|error| format!("Could not verify {}: {error}", dst.display()))?;
        if !dst_meta.is_file() || dst_meta.len() != expected_len || written != expected_len {
            return Err(format!(
                "Copy verification failed for {} (expected {expected_len} bytes, wrote {written}, on disk {})",
                dst.display(),
                dst_meta.len()
            ));
        }

        Ok((written, hasher.finalize().to_hex().to_string()))
    })();

    if copy_result.is_err() {
        let _ = fs::remove_file(dst);
    }
    copy_result
}

pub fn sanitize_filename(name: &str) -> String {
    sanitize_path_name(name, "photo.jpg")
}

pub fn prepare_intake(inputs: &[PathBuf]) -> Result<PreparedIntake, String> {
    let collected = collect_intake_files(inputs);
    let mut seen_hashes = HashSet::new();
    let mut images = Vec::with_capacity(collected.images.len());
    let mut duplicates_skipped = 0usize;

    for source in collected.images {
        let hash = hash_file_blake3(&source)?;
        if !seen_hashes.insert(hash.clone()) {
            duplicates_skipped += 1;
            continue;
        }
        let file_name = source
            .file_name()
            .and_then(|name| name.to_str())
            .map(sanitize_filename)
            .unwrap_or_else(|| "photo.jpg".to_string());
        images.push(PreparedImage {
            source,
            file_name,
            content_hash: hash,
        });
    }

    Ok(PreparedIntake {
        images,
        duplicates_skipped,
        non_images_skipped: collected.non_images_skipped,
    })
}

pub fn commit_activity_import(
    vault: &mut OpenedVault,
    activity_id: i64,
    prepared: PreparedIntake,
) -> Result<ImportSummary, String> {
    let activity_exists: bool = vault
        .conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE id = ?1)",
            params![activity_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !activity_exists {
        return Err("That activity no longer exists.".to_string());
    }

    let mut existing_hashes = load_existing_hashes(&vault.conn)?;
    let canon_vault = fs::canonicalize(&vault.root).unwrap_or_else(|_| vault.root.clone());

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut added = 0usize;
    let mut duplicates_skipped = prepared.duplicates_skipped;
    let mut verified_originals: Vec<PathBuf> = Vec::new();

    let result = (|| -> Result<(), String> {
        for (index, item) in prepared.images.into_iter().enumerate() {
            if existing_hashes.contains(&item.content_hash) {
                duplicates_skipped += 1;
                continue;
            }

            let pending_path = format!("__pending__/{index}/{}", item.content_hash);
            tx.execute(
                "INSERT INTO photos (activity_id, path, content_hash) VALUES (?1, ?2, ?3)",
                params![activity_id, pending_path, item.content_hash],
            )
            .map_err(|error| error.to_string())?;
            let photo_id = tx.last_insert_rowid();

            let file_name = sanitize_filename(&item.file_name);
            let rel_path = format!("{ASSETS_DIR_NAME}/photos/{photo_id}/{file_name}");
            let asset_dir = vault
                .root
                .join(ASSETS_DIR_NAME)
                .join("photos")
                .join(photo_id.to_string());
            let abs_dst = asset_dir.join(&file_name);
            created_dirs.push(asset_dir);

            let (_bytes, written_hash) = copy_and_verify(&item.source, &abs_dst)?;
            if written_hash != item.content_hash {
                return Err(format!(
                    "Source file changed while copying: {}",
                    item.source.display()
                ));
            }

            tx.execute(
                "UPDATE photos SET path = ?1 WHERE id = ?2",
                params![rel_path, photo_id],
            )
            .map_err(|error| error.to_string())?;

            existing_hashes.insert(item.content_hash);
            added += 1;

            if let Ok(canon_src) = fs::canonicalize(&item.source) {
                if !canon_src.starts_with(&canon_vault) {
                    verified_originals.push(canon_src);
                }
            }
        }
        Ok(())
    })();

    if let Err(error) = result {
        cleanup_dirs(&created_dirs);
        return Err(error);
    }

    if let Err(error) = tx.commit() {
        cleanup_dirs(&created_dirs);
        return Err(error.to_string());
    }

    Ok(ImportSummary {
        added,
        duplicates_skipped,
        non_images_skipped: prepared.non_images_skipped,
        verified_originals,
    })
}

pub fn load_existing_hashes(conn: &rusqlite::Connection) -> Result<HashSet<String>, String> {
    let mut stmt = conn
        .prepare("SELECT content_hash FROM photos WHERE content_hash IS NOT NULL")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;
    let mut hashes = HashSet::new();
    for row in rows {
        hashes.insert(row.map_err(|error| error.to_string())?);
    }
    Ok(hashes)
}

fn cleanup_dirs(dirs: &[PathBuf]) {
    for dir in dirs.iter().rev() {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Rust-side session allowlist of external original files that have been
/// byte-verified copied into the Vault. Only paths present here (and strictly
/// outside the active Vault root) may be moved to OS Trash via
/// `trash_import_originals`.
#[derive(Default)]
pub struct VerifiedOriginals {
    paths: Mutex<HashSet<PathBuf>>,
}

impl VerifiedOriginals {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, paths: impl IntoIterator<Item = PathBuf>) {
        if let Ok(mut guard) = self.paths.lock() {
            for path in paths {
                let canonical = fs::canonicalize(&path).unwrap_or(path);
                guard.insert(canonical);
            }
        }
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.paths.lock() {
            guard.clear();
        }
    }

    pub fn trash_originals(
        &self,
        vault_root: &Path,
        requested: &[PathBuf],
        trash: &dyn TrashAdapter,
    ) -> Result<usize, String> {
        let canon_vault = fs::canonicalize(vault_root)
            .map_err(|error| format!("Could not resolve Vault folder: {error}"))?;

        let mut unique_targets: Vec<PathBuf> = Vec::with_capacity(requested.len());
        let mut seen = HashSet::new();
        for path in requested {
            let canon = fs::canonicalize(path).map_err(|_| {
                format!(
                    "Cannot move to Trash: {} is not a verified external original.",
                    path.display()
                )
            })?;
            if canon.starts_with(&canon_vault) {
                return Err(
                    "Refusing to move files inside the Vault to Trash as import originals."
                        .to_string(),
                );
            }
            if seen.insert(canon.clone()) {
                unique_targets.push(canon);
            }
        }

        let mut guard = self
            .paths
            .lock()
            .map_err(|_| "Verified originals lock is poisoned.".to_string())?;

        for target in &unique_targets {
            if !guard.contains(target) {
                return Err(format!(
                    "Refusing to move unverified file to Trash (not in verified allowlist): {}",
                    target.display()
                ));
            }
        }

        let mut trashed = 0usize;
        for target in unique_targets {
            trash.trash(&target)?;
            guard.remove(&target);
            trashed += 1;
        }
        Ok(trashed)
    }
}

#[cfg(test)]
pub fn import_photos_to_activity(
    vault: &mut OpenedVault,
    activity_id: i64,
    inputs: &[PathBuf],
) -> Result<ImportSummary, String> {
    let prepared = prepare_intake(inputs)?;
    commit_activity_import(vault, activity_id, prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::vault::{init_new_vault, ASSETS_DIR_NAME};
    use rusqlite::params;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-intake-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn classify_filename_distinguishes_supported_images_noise_and_non_images() {
        for ext in [
            "jpg", "JPG", "jpeg", "PNG", "heic", "HEIF", "webp", "bmp", "gif",
        ] {
            assert_eq!(
                classify_filename(&format!("photo.{ext}")),
                IntakeKind::Image,
                "expected .{ext} to be classified as Image"
            );
        }

        for noise in [
            ".DS_Store",
            ".hidden.jpg",
            "._IMG_0001.jpg",
            "~$report.docx",
            "~$photo.jpg",
            "IMG_0001.jpg.crdownload",
            "photo.download",
            "upload.PART",
            "scratch.tmp",
        ] {
            assert_eq!(
                classify_filename(noise),
                IntakeKind::IgnoredNoise,
                "expected {noise} to be silently ignored"
            );
        }

        for non_image in ["clip.mov", "notes.pdf", "README.txt", "raw.dng", "noext"] {
            assert_eq!(
                classify_filename(non_image),
                IntakeKind::NonImage,
                "expected {non_image} to be counted as NonImage"
            );
        }
    }

    #[test]
    fn collect_intake_files_walks_folders_recursively_skips_symlinks_noise_and_counts_non_images() {
        let root = scratch_dir("collect-walk");
        let drop_dir = root.join("Event Photos");
        let sub_dir = drop_dir.join("Afternoon");
        let hidden_dir = drop_dir.join(".Spotlight-V100");
        let outside_dir = root.join("Outside");

        fs::create_dir_all(&sub_dir).unwrap();
        fs::create_dir_all(&hidden_dir).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        let img1 = drop_dir.join("IMG_001.JPG");
        let img2 = sub_dir.join("IMG_002.heic");
        let loose_img = root.join("loose.webp");
        let outside_img = outside_dir.join("secret.jpg");

        fs::write(&img1, b"img1").unwrap();
        fs::write(&img2, b"img2").unwrap();
        fs::write(&loose_img, b"loose").unwrap();
        fs::write(&outside_img, b"secret").unwrap();

        // Noise files (silently ignored)
        fs::write(drop_dir.join(".DS_Store"), b"noise").unwrap();
        fs::write(drop_dir.join("~$temp.jpg"), b"noise").unwrap();
        fs::write(sub_dir.join("partial.crdownload"), b"noise").unwrap();
        fs::write(hidden_dir.join("hidden.jpg"), b"noise").unwrap();

        // Non-image files (counted as skipped)
        fs::write(drop_dir.join("video.mov"), b"mov").unwrap();
        fs::write(sub_dir.join("handout.pdf"), b"pdf").unwrap();

        // Symlinks (file symlink + dir symlink + top-level symlink) must NOT be followed
        let file_link = drop_dir.join("linked.jpg");
        let dir_link = drop_dir.join("linked-dir");
        let top_link = root.join("top-link.jpg");
        symlink(&outside_img, &file_link).unwrap();
        symlink(&outside_dir, &dir_link).unwrap();
        symlink(&outside_img, &top_link).unwrap();

        let collected = collect_intake_files(&[drop_dir.clone(), loose_img.clone(), top_link]);

        assert_eq!(collected.images, vec![img2, img1, loose_img]);
        assert_eq!(collected.non_images_skipped, 2);

        fs::remove_dir_all(&root).unwrap();
    }

    fn setup_vault_with_activity(label: &str) -> (PathBuf, OpenedVault, i64) {
        let root = scratch_dir(label);
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let semester_id = vault.conn.last_insert_rowid();
        let activity_id = db::create_activity(
            &vault.conn,
            "Field Trip",
            None,
            None,
            "2026-09-10",
            semester_id,
            None,
        )
        .unwrap();
        (root, vault, activity_id)
    }

    #[test]
    fn import_photos_to_activity_copies_verifies_records_vault_relative_paths_and_hashes() {
        let (root, mut vault, activity_id) = setup_vault_with_activity("direct-import");
        let drop_dir = root.join("Drop");
        let sub_dir = drop_dir.join("Nested");
        fs::create_dir_all(&sub_dir).unwrap();

        let img1 = drop_dir.join("one.jpg");
        let img2 = sub_dir.join("two.PNG");
        let mov = drop_dir.join("clip.mov");
        fs::write(&img1, b"jpeg-bytes-one").unwrap();
        fs::write(&img2, b"png-bytes-two").unwrap();
        fs::write(&mov, b"video-bytes").unwrap();
        fs::write(drop_dir.join(".DS_Store"), b"noise").unwrap();

        let summary = import_photos_to_activity(&mut vault, activity_id, &[drop_dir]).unwrap();

        assert_eq!(summary.added, 2);
        assert_eq!(summary.duplicates_skipped, 0);
        assert_eq!(summary.non_images_skipped, 1);
        assert_eq!(summary.verified_originals.len(), 2);

        // External originals are never deleted automatically.
        assert!(img1.is_file());
        assert!(img2.is_file());

        let rows: Vec<(i64, String, Option<String>)> = vault
            .conn
            .prepare("SELECT id, path, content_hash FROM photos WHERE activity_id = ?1 ORDER BY id")
            .unwrap()
            .query_map(params![activity_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(rows.len(), 2);

        for (id, rel_path, hash) in &rows {
            assert!(
                rel_path.starts_with(&format!("assets/photos/{id}/")),
                "expected ID-scoped vault-relative path, got {rel_path}"
            );
            assert!(!Path::new(rel_path).is_absolute());
            let abs = vault.resolve(rel_path);
            assert!(abs.is_file(), "expected copied file at {}", abs.display());
            let actual_hash = hash_file_blake3(&abs).unwrap();
            assert_eq!(hash.as_deref(), Some(actual_hash.as_str()));
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn import_photos_to_activity_skips_blake3_duplicates_in_vault_and_same_batch() {
        let (root, mut vault, activity_id) = setup_vault_with_activity("dedup");
        let incoming = root.join("Incoming");
        fs::create_dir_all(&incoming).unwrap();

        let a = incoming.join("a.jpg");
        let a_copy = incoming.join("a-copy.jpg");
        let b = incoming.join("b.jpg");
        fs::write(&a, b"same-image-bytes").unwrap();
        fs::write(&a_copy, b"same-image-bytes").unwrap();
        fs::write(&b, b"different-image-bytes").unwrap();

        let first =
            import_photos_to_activity(&mut vault, activity_id, &[a.clone(), a_copy.clone()])
                .unwrap();
        assert_eq!(first.added, 1);
        assert_eq!(first.duplicates_skipped, 1);
        assert_eq!(first.verified_originals.len(), 1);

        // Second activity re-dropping a.jpg (already in Vault) alongside new b.jpg.
        let semester_id: i64 = vault
            .conn
            .query_row("SELECT id FROM semesters LIMIT 1", [], |r| r.get(0))
            .unwrap();
        let activity2 = db::create_activity(
            &vault.conn,
            "Second",
            None,
            None,
            "2026-09-11",
            semester_id,
            None,
        )
        .unwrap();

        let second =
            import_photos_to_activity(&mut vault, activity2, &[a.clone(), b.clone()]).unwrap();
        assert_eq!(second.added, 1);
        assert_eq!(second.duplicates_skipped, 1);
        assert_eq!(second.verified_originals.len(), 1);

        let total_photos: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total_photos, 2);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn commit_activity_import_rolls_back_files_and_db_rows_on_mid_batch_error() {
        let (root, mut vault, activity_id) = setup_vault_with_activity("rollback");
        let incoming = root.join("Incoming");
        fs::create_dir_all(&incoming).unwrap();

        let first = incoming.join("first.jpg");
        let second = incoming.join("second.jpg");
        fs::write(&first, b"first-photo-bytes").unwrap();
        fs::write(&second, b"second-photo-bytes").unwrap();

        let prepared = prepare_intake(&[first.clone(), second.clone()]).unwrap();
        assert_eq!(prepared.images.len(), 2);

        // Simulate source disappearing before copy step of the second image.
        fs::remove_file(&second).unwrap();

        let err = commit_activity_import(&mut vault, activity_id, prepared)
            .err()
            .unwrap();
        assert!(!err.is_empty());

        let count: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "DB rows must be rolled back on mid-batch error");

        let photos_dir = vault.root.join(ASSETS_DIR_NAME).join("photos");
        let leftover = if photos_dir.is_dir() {
            fs::read_dir(&photos_dir).unwrap().count()
        } else {
            0
        };
        assert_eq!(
            leftover, 0,
            "Copied files/directories must be rolled back on mid-batch error"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn verified_originals_trashes_verified_external_paths_and_removes_them_from_allowlist() {
        let (root, mut vault, activity_id) = setup_vault_with_activity("trash-originals");
        let incoming = root.join("Desktop");
        fs::create_dir_all(&incoming).unwrap();
        let a = incoming.join("a.jpg");
        let b = incoming.join("b.png");
        fs::write(&a, b"photo-a").unwrap();
        fs::write(&b, b"photo-b").unwrap();

        let summary =
            import_photos_to_activity(&mut vault, activity_id, &[a.clone(), b.clone()]).unwrap();
        assert_eq!(summary.verified_originals.len(), 2);

        let allowlist = VerifiedOriginals::new();
        allowlist.record(summary.verified_originals.clone());

        let fake_trash = crate::vault::tests::FakeTrashAdapter::new();
        let count = allowlist
            .trash_originals(&vault.root, &summary.verified_originals, &fake_trash)
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(fake_trash.paths().len(), 2);
        assert!(!a.exists());
        assert!(!b.exists());

        // Vault copies remain intact.
        let stored_paths: Vec<String> = vault
            .conn
            .prepare("SELECT path FROM photos")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(stored_paths.len(), 2);
        for rel in stored_paths {
            assert!(vault.resolve(&rel).is_file());
        }

        // Second attempt on already-trashed path is rejected (removed from allowlist).
        assert!(allowlist
            .trash_originals(&vault.root, &summary.verified_originals, &fake_trash)
            .is_err());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn verified_originals_rejects_unverified_paths_and_paths_inside_vault() {
        let (root, mut vault, activity_id) = setup_vault_with_activity("allowlist-guard");
        let incoming = root.join("Desktop");
        fs::create_dir_all(&incoming).unwrap();
        let verified_file = incoming.join("verified.jpg");
        let unverified_file = incoming.join("untouched.jpg");
        fs::write(&verified_file, b"verified-bytes").unwrap();
        fs::write(&unverified_file, b"unverified-bytes").unwrap();

        let summary =
            import_photos_to_activity(&mut vault, activity_id, &[verified_file.clone()]).unwrap();
        let allowlist = VerifiedOriginals::new();
        allowlist.record(summary.verified_originals.clone());

        let fake_trash = crate::vault::tests::FakeTrashAdapter::new();

        // Mixing a verified path with an unverified path rejects the whole call without trashing anything.
        let err = allowlist
            .trash_originals(
                &vault.root,
                &[verified_file.clone(), unverified_file.clone()],
                &fake_trash,
            )
            .err()
            .unwrap();
        assert!(err.contains("allowlist") || err.contains("verified"));
        assert!(fake_trash.paths().is_empty());
        assert!(verified_file.is_file());
        assert!(unverified_file.is_file());

        // A file inside the Vault root is rejected even if somehow added to the allowlist.
        let inside_vault = vault.root.join("inbox").join("inside.jpg");
        fs::write(&inside_vault, b"inside-vault-bytes").unwrap();
        let inside_summary =
            import_photos_to_activity(&mut vault, activity_id, &[inside_vault.clone()]).unwrap();
        assert!(
            inside_summary.verified_originals.is_empty(),
            "files inside the Vault must never enter verified_originals"
        );

        let canon_inside = fs::canonicalize(&inside_vault).unwrap();
        allowlist.record([canon_inside.clone()]);
        let vault_err = allowlist
            .trash_originals(&vault.root, &[canon_inside], &fake_trash)
            .err()
            .unwrap();
        assert!(vault_err.contains("Vault"));
        assert!(fake_trash.paths().is_empty());
        assert!(inside_vault.is_file());

        // clear() empties the allowlist (used on Vault switch).
        allowlist.clear();
        assert!(allowlist
            .trash_originals(&vault.root, &[verified_file.clone()], &fake_trash)
            .is_err());

        fs::remove_dir_all(&root).unwrap();
    }
}
