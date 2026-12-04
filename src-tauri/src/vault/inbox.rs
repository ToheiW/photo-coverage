use crate::vault::intake::{
    classify_filename, copy_and_verify, hash_file_blake3, load_existing_hashes, sanitize_filename,
    ImportSummary, IntakeKind,
};
use crate::vault::{
    prune_empty_ancestors, sanitize_path_name, OpenedVault, TrashAdapter, ASSETS_DIR_NAME,
    INBOX_DIR_NAME,
};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub relative_path: String,
    pub path: String,
    pub file_name: String,
    pub subfolder: Option<String>,
    pub modified_ms: u64,
    pub size_bytes: u64,
}

pub fn inbox_dir(vault_root: &Path) -> PathBuf {
    vault_root.join(INBOX_DIR_NAME)
}

/// Scans `<vault>/inbox/` directly from disk with no SQLite rows created.
/// Ignores OS noise, partial downloads, non-images, and symlinks.
/// Root-level photos are ordered newest-first; subfolder items preserve their
/// relative subfolder path for grouped display.
pub fn scan_inbox(vault_root: &Path) -> Result<Vec<InboxItem>, String> {
    let root = inbox_dir(vault_root);
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let mut items = Vec::new();
    scan_dir(&root, &root, &mut items)?;

    items.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });
    Ok(items)
}

fn scan_dir(inbox_root: &Path, current: &Path, out: &mut Vec<InboxItem>) -> Result<(), String> {
    let entries = fs::read_dir(current)
        .map_err(|error| format!("Could not read Inbox folder {}: {error}", current.display()))?;

    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if file_type.is_dir() {
            if name.starts_with('.') || name.starts_with("~$") {
                continue;
            }
            scan_dir(inbox_root, &path, out)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if classify_filename(name) != IntakeKind::Image {
            continue;
        }

        let rel = path
            .strip_prefix(inbox_root)
            .map_err(|_| "Could not compute Inbox relative path.".to_string())?;
        let parts: Vec<String> = rel
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        let relative_path = parts.join("/");
        let subfolder = if parts.len() > 1 {
            Some(parts[..parts.len() - 1].join("/"))
        } else {
            None
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|dur| dur.as_millis() as u64)
            .unwrap_or(0);

        out.push(InboxItem {
            relative_path,
            path: path.to_string_lossy().into_owned(),
            file_name: name.to_string(),
            subfolder,
            modified_ms,
            size_bytes: meta.len(),
        });
    }

    Ok(())
}

/// Validates a frontend-supplied relative Inbox path against path traversal,
/// backslashes, leading/trailing slashes, null bytes, symlinks, and canonical
/// prefix escape outside `<vault>/inbox/`.
pub fn validate_inbox_relative_path(
    vault_root: &Path,
    relative_path: &str,
) -> Result<PathBuf, String> {
    if relative_path.is_empty()
        || relative_path.contains('\0')
        || relative_path.contains('\\')
        || relative_path.starts_with('/')
        || relative_path.ends_with('/')
    {
        return Err("Invalid Inbox path.".to_string());
    }

    let rel = Path::new(relative_path);
    let mut has_component = false;
    for component in rel.components() {
        match component {
            Component::Normal(part) => {
                let Some(text) = part.to_str() else {
                    return Err("Invalid Inbox path.".to_string());
                };
                if text.is_empty() || text == "." || text == ".." {
                    return Err("Invalid Inbox path.".to_string());
                }
                has_component = true;
            }
            _ => return Err("Invalid Inbox path.".to_string()),
        }
    }
    if !has_component {
        return Err("Invalid Inbox path.".to_string());
    }

    let inbox_root = inbox_dir(vault_root);
    let canon_inbox = fs::canonicalize(&inbox_root)
        .map_err(|error| format!("Could not resolve Inbox folder: {error}"))?;
    let candidate = inbox_root.join(rel);

    // Reject symlinks on the target or any intermediate ancestor inside inbox/.
    let mut cursor = inbox_root.clone();
    for component in rel.components() {
        cursor.push(component);
        let meta = fs::symlink_metadata(&cursor)
            .map_err(|_| format!("Inbox file no longer exists: {relative_path}"))?;
        if meta.file_type().is_symlink() {
            return Err("Symlinks are not allowed in the Inbox.".to_string());
        }
    }

    let meta = fs::symlink_metadata(&candidate)
        .map_err(|_| format!("Inbox file no longer exists: {relative_path}"))?;
    if !meta.file_type().is_file() {
        return Err(format!("Inbox target is not a file: {relative_path}"));
    }

    let canon_target = fs::canonicalize(&candidate)
        .map_err(|error| format!("Could not resolve Inbox file: {error}"))?;
    if !canon_target.starts_with(&canon_inbox) || canon_target == canon_inbox {
        return Err("Invalid Inbox path.".to_string());
    }

    Ok(canon_target)
}

#[derive(Debug, Clone)]
struct CollectedInboxCandidate {
    source: PathBuf,
    subfolder_segments: Vec<String>,
    file_name: String,
}

fn collect_inbox_candidates(inputs: &[PathBuf]) -> (Vec<CollectedInboxCandidate>, usize) {
    let mut candidates = Vec::new();
    let mut non_images_skipped = 0usize;
    for input in inputs {
        let Ok(meta) = fs::symlink_metadata(input) else {
            continue;
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_file() {
            let Some(name) = input.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            match classify_filename(name) {
                IntakeKind::Image => candidates.push(CollectedInboxCandidate {
                    source: input.to_path_buf(),
                    subfolder_segments: Vec::new(),
                    file_name: sanitize_filename(name),
                }),
                IntakeKind::NonImage => non_images_skipped += 1,
                IntakeKind::IgnoredNoise => {}
            }
        } else if file_type.is_dir() {
            let Some(folder_name) = input.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if folder_name.starts_with('.') || folder_name.starts_with("~$") {
                continue;
            }
            let safe_folder = sanitize_segment(folder_name);
            collect_dir_candidates(
                input,
                &[safe_folder],
                &mut candidates,
                &mut non_images_skipped,
            );
        }
    }
    (candidates, non_images_skipped)
}

fn collect_dir_candidates(
    dir: &Path,
    prefix: &[String],
    candidates: &mut Vec<CollectedInboxCandidate>,
    non_images_skipped: &mut usize,
) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read_dir
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    for child in entries {
        let Ok(meta) = fs::symlink_metadata(&child) else {
            continue;
        };
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            continue;
        }
        let Some(name) = child.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if file_type.is_dir() {
            if name.starts_with('.') || name.starts_with("~$") {
                continue;
            }
            let mut next_prefix = prefix.to_vec();
            next_prefix.push(sanitize_segment(name));
            collect_dir_candidates(&child, &next_prefix, candidates, non_images_skipped);
        } else if file_type.is_file() {
            match classify_filename(name) {
                IntakeKind::Image => {
                    let file_name = sanitize_filename(name);
                    candidates.push(CollectedInboxCandidate {
                        source: child,
                        subfolder_segments: prefix.to_vec(),
                        file_name,
                    });
                }
                IntakeKind::NonImage => *non_images_skipped += 1,
                IntakeKind::IgnoredNoise => {}
            }
        }
    }
}

fn sanitize_segment(name: &str) -> String {
    sanitize_path_name(name, "Folder")
}

fn unique_inbox_destination(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("photo");
    let ext = path.extension().and_then(|value| value.to_str());

    let mut suffix = 2u32;
    loop {
        let next_name = match ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({suffix}).{ext}"),
            _ => format!("{stem} ({suffix})"),
        };
        let next = dir.join(next_name);
        if !next.exists() {
            return next;
        }
        suffix += 1;
    }
}

/// Copies and byte-verifies dropped files/folders into `<vault>/inbox/`,
/// preserving folder structure, disambiguating filename collisions without
/// overwriting, skipping exact BLAKE3 duplicates already in the Vault (managed
/// photos or already in Inbox) or within the same drop batch, and returning
/// external verified originals for the opt-in Trash toast.
pub fn import_to_inbox_with_hashes(
    vault_root: &Path,
    mut existing_hashes: HashSet<String>,
    inputs: &[PathBuf],
) -> Result<ImportSummary, String> {
    let inbox_root = inbox_dir(vault_root);
    fs::create_dir_all(&inbox_root)
        .map_err(|error| format!("Could not prepare Inbox folder: {error}"))?;

    let (candidates, non_images_skipped) = collect_inbox_candidates(inputs);

    for existing in scan_inbox(vault_root)? {
        if let Ok(hash) = hash_file_blake3(Path::new(&existing.path)) {
            existing_hashes.insert(hash);
        }
    }

    let canon_vault = fs::canonicalize(vault_root).unwrap_or_else(|_| vault_root.to_path_buf());

    let mut created_files: Vec<PathBuf> = Vec::new();
    let mut added = 0usize;
    let mut duplicates_skipped = 0usize;
    let mut verified_originals: Vec<PathBuf> = Vec::new();

    let copy_result = (|| -> Result<(), String> {
        for candidate in candidates {
            let hash = hash_file_blake3(&candidate.source)?;
            if existing_hashes.contains(&hash) {
                duplicates_skipped += 1;
                continue;
            }

            let mut target_dir = inbox_root.clone();
            for seg in &candidate.subfolder_segments {
                target_dir.push(seg);
            }
            fs::create_dir_all(&target_dir).map_err(|error| {
                format!(
                    "Could not create Inbox subfolder {}: {error}",
                    target_dir.display()
                )
            })?;

            let dst = unique_inbox_destination(&target_dir, &candidate.file_name);
            let (_bytes, written_hash) = copy_and_verify(&candidate.source, &dst)?;
            if written_hash != hash {
                let _ = fs::remove_file(&dst);
                return Err(format!(
                    "Source file changed while copying: {}",
                    candidate.source.display()
                ));
            }

            created_files.push(dst);
            existing_hashes.insert(hash);
            added += 1;

            if let Ok(canon_src) = fs::canonicalize(&candidate.source) {
                if !canon_src.starts_with(&canon_vault) {
                    verified_originals.push(canon_src);
                }
            }
        }
        Ok(())
    })();

    if let Err(error) = copy_result {
        for file in created_files.iter().rev() {
            let _ = fs::remove_file(file);
            prune_empty_inbox_ancestors(&inbox_root, file.parent());
        }
        return Err(error);
    }

    Ok(ImportSummary {
        added,
        duplicates_skipped,
        non_images_skipped,
        verified_originals,
    })
}

#[cfg(test)]
pub fn import_to_inbox(vault: &OpenedVault, inputs: &[PathBuf]) -> Result<ImportSummary, String> {
    let existing_hashes = load_existing_hashes(&vault.conn)?;
    import_to_inbox_with_hashes(&vault.root, existing_hashes, inputs)
}

/// Moves validated Inbox files to OS Trash via `TrashAdapter` and prunes any
/// emptied subfolders up to (never including) `<vault>/inbox/`.
pub fn trash_inbox_items(
    vault_root: &Path,
    relative_paths: &[String],
    trash: &dyn TrashAdapter,
) -> Result<usize, String> {
    let mut targets: Vec<PathBuf> = Vec::with_capacity(relative_paths.len());
    let mut seen = HashSet::new();
    for rel in relative_paths {
        let validated = validate_inbox_relative_path(vault_root, rel)?;
        if seen.insert(validated.clone()) {
            targets.push(validated);
        }
    }

    let inbox_root = fs::canonicalize(inbox_dir(vault_root))
        .unwrap_or_else(|_| inbox_dir(vault_root));

    let mut trashed = 0usize;
    for target in targets {
        trash.trash(&target)?;
        trashed += 1;
        prune_empty_inbox_ancestors(&inbox_root, target.parent());
    }

    Ok(trashed)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageOutcome {
    pub moved: usize,
    pub duplicates_skipped: usize,
    pub photo_ids: Vec<i64>,
}

struct RelocatedFile {
    original_inbox_path: PathBuf,
    moved_asset_path: PathBuf,
    asset_dir: PathBuf,
}

/// Moves `src` to `dst` using atomic rename, falling back to byte-verified copy
/// + remove when rename fails across volumes or mount points.
pub fn move_file_with_fallback(src: &Path, dst: &Path, expected_hash: &str) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create folder {}: {error}", parent.display()))?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_rename_err) => move_file_copy_verify_remove(src, dst, expected_hash),
    }
}

fn move_file_copy_verify_remove(src: &Path, dst: &Path, expected_hash: &str) -> Result<(), String> {
    let (_bytes, written_hash) = copy_and_verify(src, dst)?;
    if written_hash != expected_hash {
        let _ = fs::remove_file(dst);
        return Err(format!(
            "Source file changed while moving: {}",
            src.display()
        ));
    }
    if let Err(error) = fs::remove_file(src) {
        let _ = fs::remove_file(dst);
        return Err(format!(
            "Could not remove Inbox source {} after verified copy: {error}",
            src.display()
        ));
    }
    Ok(())
}

fn rollback_relocated_files(relocated: &[RelocatedFile], pending_dir: Option<&Path>) {
    if let Some(dir) = pending_dir {
        let _ = fs::remove_dir_all(dir);
    }
    for entry in relocated.iter().rev() {
        if let Some(parent) = entry.original_inbox_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if entry.moved_asset_path.is_file() {
            if fs::rename(&entry.moved_asset_path, &entry.original_inbox_path).is_err() {
                if let Ok((_, _)) =
                    copy_and_verify(&entry.moved_asset_path, &entry.original_inbox_path)
                {
                    let _ = fs::remove_file(&entry.moved_asset_path);
                }
            }
        }
        let _ = fs::remove_dir_all(&entry.asset_dir);
    }
}

/// Transactionally files validated Inbox photos into an existing activity.
pub fn triage_inbox_to_activity(
    vault: &mut OpenedVault,
    relative_paths: &[String],
    activity_id: i64,
) -> Result<TriageOutcome, String> {
    triage_inbox_with_mover(
        vault,
        relative_paths,
        Some(activity_id),
        move_file_with_fallback,
    )
}

/// Transactionally files validated Inbox photos into Unassigned (`activity_id IS NULL`).
pub fn triage_inbox_to_unassigned(
    vault: &mut OpenedVault,
    relative_paths: &[String],
) -> Result<TriageOutcome, String> {
    triage_inbox_with_mover(vault, relative_paths, None, move_file_with_fallback)
}

fn triage_inbox_with_mover<F>(
    vault: &mut OpenedVault,
    relative_paths: &[String],
    target_activity_id: Option<i64>,
    mut mover: F,
) -> Result<TriageOutcome, String>
where
    F: FnMut(&Path, &Path, &str) -> Result<(), String>,
{
    if let Some(activity_id) = target_activity_id {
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
    }

    // Validate every relative path upfront before modifying any file or DB row.
    let mut validated: Vec<(PathBuf, String)> = Vec::with_capacity(relative_paths.len());
    let mut seen_paths = HashSet::new();
    for rel in relative_paths {
        let abs_src = validate_inbox_relative_path(&vault.root, rel)?;
        let raw_name = abs_src
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| "Only supported image files can be filed from the Inbox.".to_string())?;
        if classify_filename(raw_name) != IntakeKind::Image {
            return Err(format!(
                "Only supported image files can be filed from the Inbox: {raw_name}"
            ));
        }
        let file_name = sanitize_filename(raw_name);
        if seen_paths.insert(abs_src.clone()) {
            validated.push((abs_src, file_name));
        }
    }

    if validated.is_empty() {
        return Ok(TriageOutcome::default());
    }

    let mut existing_hashes = load_existing_hashes(&vault.conn)?;
    let canon_inbox =
        fs::canonicalize(inbox_dir(&vault.root)).unwrap_or_else(|_| inbox_dir(&vault.root));

    let tx = vault
        .conn
        .transaction()
        .map_err(|error| error.to_string())?;

    let mut relocated: Vec<RelocatedFile> = Vec::new();
    let mut pending_dir: Option<PathBuf> = None;
    let mut photo_ids: Vec<i64> = Vec::new();
    let mut duplicates_skipped = 0usize;

    let work_result = (|| -> Result<(), String> {
        for (index, (abs_src, file_name)) in validated.into_iter().enumerate() {
            let hash = hash_file_blake3(&abs_src)?;
            if existing_hashes.contains(&hash) {
                duplicates_skipped += 1;
                continue;
            }

            let pending_path = format!("__pending_triage__/{index}/{hash}");
            tx.execute(
                "INSERT INTO photos (activity_id, path, content_hash) VALUES (?1, ?2, ?3)",
                params![target_activity_id, pending_path, hash],
            )
            .map_err(|error| error.to_string())?;
            let photo_id = tx.last_insert_rowid();

            let rel_path = format!("{ASSETS_DIR_NAME}/photos/{photo_id}/{file_name}");
            let asset_dir = vault
                .root
                .join(ASSETS_DIR_NAME)
                .join("photos")
                .join(photo_id.to_string());
            let abs_dst = asset_dir.join(&file_name);
            pending_dir = Some(asset_dir.clone());

            mover(&abs_src, &abs_dst, &hash)?;
            pending_dir = None;

            relocated.push(RelocatedFile {
                original_inbox_path: abs_src,
                moved_asset_path: abs_dst,
                asset_dir,
            });

            tx.execute(
                "UPDATE photos SET path = ?1 WHERE id = ?2",
                params![rel_path, photo_id],
            )
            .map_err(|error| error.to_string())?;

            existing_hashes.insert(hash);
            photo_ids.push(photo_id);
        }
        Ok(())
    })();

    if let Err(error) = work_result {
        rollback_relocated_files(&relocated, pending_dir.as_deref());
        return Err(error);
    }

    if let Err(error) = tx.commit() {
        rollback_relocated_files(&relocated, None);
        return Err(error.to_string());
    }

    for entry in &relocated {
        prune_empty_inbox_ancestors(&canon_inbox, entry.original_inbox_path.parent());
    }

    Ok(TriageOutcome {
        moved: photo_ids.len(),
        duplicates_skipped,
        photo_ids,
    })
}

/// Removes empty ancestor directories starting at `start_dir` walking upward,
/// stopping strictly before `inbox_root` (never removing `inbox/` itself).
pub fn prune_empty_inbox_ancestors(inbox_root: &Path, start_dir: Option<&Path>) {
    prune_empty_ancestors(start_dir, inbox_root);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::vault::tests::FakeTrashAdapter;
    use crate::vault::{init_new_vault, intake};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::Duration;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-inbox-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn setup_vault(label: &str) -> (PathBuf, OpenedVault) {
        let root = scratch_dir(label);
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let opened = init_new_vault(&app_data, &vault_dir).unwrap();
        (root, opened)
    }

    #[test]
    fn scan_inbox_reads_disk_preserves_subfolders_filters_noise_symlinks_and_creates_no_db_rows() {
        let (root, vault) = setup_vault("scan");
        let inbox = inbox_dir(&vault.root);

        // Loose files with distinct mtimes so newest-first ordering is deterministic.
        let older = inbox.join("older.jpg");
        fs::write(&older, b"older-img").unwrap();
        thread::sleep(Duration::from_millis(20));
        let newer = inbox.join("newer.heic");
        fs::write(&newer, b"newer-img").unwrap();

        // Subfolder and nested subfolder.
        let event_dir = inbox.join("Sports Day").join("Finals");
        fs::create_dir_all(&event_dir).unwrap();
        fs::write(event_dir.join("race.png"), b"race-img").unwrap();

        // Noise, partial downloads, non-images, hidden dir.
        fs::write(inbox.join(".DS_Store"), b"junk").unwrap();
        fs::write(inbox.join("~$temp.jpg"), b"temp").unwrap();
        fs::write(inbox.join("photo.crdownload"), b"partial").unwrap();
        fs::write(inbox.join("clip.mov"), b"video").unwrap();
        fs::write(inbox.join("notes.pdf"), b"pdf").unwrap();
        let hidden_dir = inbox.join(".hidden");
        fs::create_dir_all(&hidden_dir).unwrap();
        fs::write(hidden_dir.join("secret.jpg"), b"hidden").unwrap();

        // Symlinked file and symlinked dir outside the Vault must be ignored.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let outside_file = root.join("outside.jpg");
            fs::write(&outside_file, b"outside").unwrap();
            symlink(&outside_file, inbox.join("linked.jpg")).unwrap();

            let outside_dir = root.join("outside-dir");
            fs::create_dir_all(&outside_dir).unwrap();
            fs::write(outside_dir.join("escape.jpg"), b"escape").unwrap();
            symlink(&outside_dir, inbox.join("linked-dir")).unwrap();
        }

        let items = scan_inbox(&vault.root).unwrap();
        let rel_paths: Vec<&str> = items.iter().map(|i| i.relative_path.as_str()).collect();
        assert_eq!(items.len(), 3);
        assert!(rel_paths.contains(&"newer.heic"));
        assert!(rel_paths.contains(&"older.jpg"));
        assert!(rel_paths.contains(&"Sports Day/Finals/race.png"));

        // Loose root files appear newest-first.
        let loose: Vec<&InboxItem> = items.iter().filter(|i| i.subfolder.is_none()).collect();
        assert_eq!(loose[0].file_name, "newer.heic");
        assert_eq!(loose[1].file_name, "older.jpg");

        let nested = items
            .iter()
            .find(|i| i.file_name == "race.png")
            .expect("nested image");
        assert_eq!(nested.subfolder.as_deref(), Some("Sports Day/Finals"));

        // No SQLite rows created.
        let photo_rows: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        assert_eq!(photo_rows, 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn validate_inbox_relative_path_rejects_traversal_slashes_backslashes_null_and_symlinks() {
        let (root, vault) = setup_vault("validate");
        let inbox = inbox_dir(&vault.root);
        fs::create_dir_all(inbox.join("Trip")).unwrap();
        let valid_file = inbox.join("Trip").join("ok.jpg");
        fs::write(&valid_file, b"ok").unwrap();

        let outside = root.join("secret.jpg");
        fs::write(&outside, b"secret").unwrap();

        assert!(validate_inbox_relative_path(&vault.root, "Trip/ok.jpg").is_ok());

        for bad in [
            "",
            "/",
            "/Trip/ok.jpg",
            "Trip/ok.jpg/",
            "../secret.jpg",
            "Trip/../../secret.jpg",
            "Trip\\ok.jpg",
            "Trip/ok.jpg\0",
            ".",
            "..",
            "Trip",
        ] {
            assert!(
                validate_inbox_relative_path(&vault.root, bad).is_err(),
                "expected {bad:?} to be rejected"
            );
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&outside, inbox.join("evil.jpg")).unwrap();
            assert!(validate_inbox_relative_path(&vault.root, "evil.jpg").is_err());

            let outside_dir = root.join("evil-dir");
            fs::create_dir_all(&outside_dir).unwrap();
            fs::write(outside_dir.join("p.jpg"), b"p").unwrap();
            symlink(&outside_dir, inbox.join("evil-dir")).unwrap();
            assert!(validate_inbox_relative_path(&vault.root, "evil-dir/p.jpg").is_err());
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn import_to_inbox_preserves_subfolders_disambiguates_collisions_and_skips_blake3_duplicates() {
        let (root, mut vault) = setup_vault("import");

        // Pre-seed one managed photo in the Vault DB to verify cross-Vault BLAKE3 dedup.
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let act = db::create_activity(&vault.conn, "Art", None, None, "2026-09-01", sem, None)
            .unwrap();

        let ext = root.join("external");
        fs::create_dir_all(&ext).unwrap();
        let already_in_vault = ext.join("existing.jpg");
        fs::write(&already_in_vault, b"same-content-in-vault").unwrap();
        let prepared = intake::prepare_intake(&[already_in_vault.clone()]).unwrap();
        intake::commit_activity_import(&mut vault, act, prepared).unwrap();

        // Prepare a dropped folder with subfolder, non-image, noise, and a Vault duplicate.
        let batch_dir = ext.join("Field Trip");
        fs::create_dir_all(batch_dir.join("Bus")).unwrap();
        let f1 = batch_dir.join("IMG_0001.jpg");
        let f2 = batch_dir.join("Bus").join("IMG_0002.png");
        let f_dup_vault = batch_dir.join("re-dropped.jpg");
        let f_dup_batch = batch_dir.join("copy-of-f1.jpg");
        fs::write(&f1, b"photo-one-bytes").unwrap();
        fs::write(&f2, b"photo-two-bytes").unwrap();
        fs::write(&f_dup_vault, b"same-content-in-vault").unwrap();
        fs::write(&f_dup_batch, b"photo-one-bytes").unwrap();
        fs::write(batch_dir.join("video.mov"), b"movie").unwrap();
        fs::write(batch_dir.join(".DS_Store"), b"noise").unwrap();

        let summary1 = import_to_inbox(&vault, &[batch_dir.clone()]).unwrap();
        assert_eq!(summary1.added, 2);
        assert_eq!(summary1.duplicates_skipped, 2);
        assert_eq!(summary1.non_images_skipped, 1);
        assert_eq!(summary1.verified_originals.len(), 2);

        let items = scan_inbox(&vault.root).unwrap();
        let rels: HashSet<String> = items.iter().map(|i| i.relative_path.clone()).collect();
        assert!(rels.contains("Field Trip/IMG_0001.jpg"));
        assert!(rels.contains("Field Trip/Bus/IMG_0002.png"));

        // Drop a different photo with the exact same filename into the same subfolder:
        // must disambiguate instead of overwriting.
        let colliding_dir = root.join("second-drop").join("Field Trip");
        fs::create_dir_all(&colliding_dir).unwrap();
        let colliding = colliding_dir.join("IMG_0001.jpg");
        fs::write(&colliding, b"brand-new-different-photo").unwrap();

        let summary2 = import_to_inbox(&vault, &[colliding_dir]).unwrap();
        assert_eq!(summary2.added, 1);
        assert_eq!(summary2.duplicates_skipped, 0);

        let items2 = scan_inbox(&vault.root).unwrap();
        let rels2: HashSet<String> = items2.iter().map(|i| i.relative_path.clone()).collect();
        assert!(rels2.contains("Field Trip/IMG_0001.jpg"));
        assert!(rels2.contains("Field Trip/IMG_0001 (2).jpg"));
        assert_eq!(
            fs::read(inbox_dir(&vault.root).join("Field Trip/IMG_0001.jpg")).unwrap(),
            b"photo-one-bytes"
        );
        assert_eq!(
            fs::read(inbox_dir(&vault.root).join("Field Trip/IMG_0001 (2).jpg")).unwrap(),
            b"brand-new-different-photo"
        );

        // Re-dropping the exact same folder skips everything already in Inbox.
        let summary3 = import_to_inbox(&vault, &[batch_dir]).unwrap();
        assert_eq!(summary3.added, 0);
        assert_eq!(summary3.duplicates_skipped, 4);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn trash_inbox_items_uses_trash_adapter_and_prunes_empty_subfolders_without_removing_inbox() {
        let (root, vault) = setup_vault("trash");
        let inbox = inbox_dir(&vault.root);
        let nested = inbox.join("Sports Day").join("Heat 1");
        fs::create_dir_all(&nested).unwrap();
        let p1 = nested.join("a.jpg");
        let p2 = nested.join("b.jpg");
        let loose = inbox.join("loose.jpg");
        fs::write(&p1, b"a").unwrap();
        fs::write(&p2, b"b").unwrap();
        fs::write(&loose, b"l").unwrap();

        let trash = FakeTrashAdapter::new();

        // Trashing one file keeps the non-empty subfolder.
        let count1 = trash_inbox_items(
            &vault.root,
            &["Sports Day/Heat 1/a.jpg".to_string()],
            &trash,
        )
        .unwrap();
        assert_eq!(count1, 1);
        assert!(nested.is_dir());
        assert!(p2.is_file());

        // Trashing the last file in the nested subfolder prunes both Heat 1 and Sports Day,
        // while keeping inbox/ itself intact.
        let count2 = trash_inbox_items(
            &vault.root,
            &["Sports Day/Heat 1/b.jpg".to_string()],
            &trash,
        )
        .unwrap();
        assert_eq!(count2, 1);
        assert!(!nested.exists());
        assert!(!inbox.join("Sports Day").exists());
        assert!(inbox.is_dir());

        // Trashing the final loose file still leaves inbox/ itself intact.
        let count3 = trash_inbox_items(&vault.root, &["loose.jpg".to_string()], &trash).unwrap();
        assert_eq!(count3, 1);
        assert!(inbox.is_dir());
        assert_eq!(trash.paths().len(), 3);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_to_activity_moves_files_to_id_scoped_assets_inserts_rows_and_prunes_empty_subfolders() {
        let (root, mut vault) = setup_vault("triage-activity");
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let act = db::create_activity(
            &vault.conn,
            "Field Trip",
            None,
            None,
            "2026-09-10",
            sem,
            None,
        )
        .unwrap();

        let inbox = inbox_dir(&vault.root);
        let nested = inbox.join("Field Trip").join("Morning");
        fs::create_dir_all(&nested).unwrap();
        let p1 = nested.join("bus.jpg");
        let p2 = inbox.join("loose.png");
        fs::write(&p1, b"bus-photo-bytes").unwrap();
        fs::write(&p2, b"loose-photo-bytes").unwrap();

        let expected_hash_1 = hash_file_blake3(&p1).unwrap();
        let expected_hash_2 = hash_file_blake3(&p2).unwrap();

        let outcome = triage_inbox_to_activity(
            &mut vault,
            &[
                "Field Trip/Morning/bus.jpg".to_string(),
                "loose.png".to_string(),
            ],
            act,
        )
        .unwrap();

        assert_eq!(outcome.moved, 2);
        assert_eq!(outcome.duplicates_skipped, 0);
        assert_eq!(outcome.photo_ids.len(), 2);

        // Original inbox files are gone and empty parent subfolders are pruned,
        // while inbox/ itself remains intact.
        assert!(!p1.exists());
        assert!(!p2.exists());
        assert!(!nested.exists());
        assert!(!inbox.join("Field Trip").exists());
        assert!(inbox.is_dir());

        // DB rows point to ID-scoped vault-relative paths under assets/photos/<id>/<filename>
        // with matching BLAKE3 hashes and actual files on disk.
        let rows: Vec<(i64, Option<i64>, String, Option<String>)> = vault
            .conn
            .prepare("SELECT id, activity_id, path, content_hash FROM photos ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].1, Some(act));
        assert_eq!(rows[0].2, format!("assets/photos/{}/bus.jpg", rows[0].0));
        assert_eq!(rows[0].3.as_deref(), Some(expected_hash_1.as_str()));
        assert_eq!(
            fs::read(vault.resolve(&rows[0].2)).unwrap(),
            b"bus-photo-bytes"
        );

        assert_eq!(rows[1].1, Some(act));
        assert_eq!(rows[1].2, format!("assets/photos/{}/loose.png", rows[1].0));
        assert_eq!(rows[1].3.as_deref(), Some(expected_hash_2.as_str()));
        assert_eq!(
            fs::read(vault.resolve(&rows[1].2)).unwrap(),
            b"loose-photo-bytes"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_to_unassigned_moves_files_with_null_activity_and_prunes_only_emptied_subfolders()
    {
        let (root, mut vault) = setup_vault("triage-unassigned");
        let inbox = inbox_dir(&vault.root);
        let group_a = inbox.join("Trip").join("Day 1");
        let group_b = inbox.join("Trip").join("Day 2");
        fs::create_dir_all(&group_a).unwrap();
        fs::create_dir_all(&group_b).unwrap();

        let p1 = group_a.join("a.jpg");
        let p2 = group_b.join("b.jpg");
        fs::write(&p1, b"day1-photo").unwrap();
        fs::write(&p2, b"day2-photo").unwrap();
        let hash1 = hash_file_blake3(&p1).unwrap();

        let outcome =
            triage_inbox_to_unassigned(&mut vault, &["Trip/Day 1/a.jpg".to_string()]).unwrap();
        assert_eq!(outcome.moved, 1);
        assert_eq!(outcome.duplicates_skipped, 0);
        assert_eq!(outcome.photo_ids.len(), 1);

        // Day 1 is pruned, but Trip and Day 2 stay because b.jpg is still there.
        assert!(!p1.exists());
        assert!(!group_a.exists());
        assert!(group_b.is_dir());
        assert!(p2.is_file());

        let (activity_id, stored_path, stored_hash): (Option<i64>, String, Option<String>) = vault
            .conn
            .query_row(
                "SELECT activity_id, path, content_hash FROM photos WHERE id = ?1",
                params![outcome.photo_ids[0]],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(activity_id, None);
        assert_eq!(
            stored_path,
            format!("assets/photos/{}/a.jpg", outcome.photo_ids[0])
        );
        assert_eq!(stored_hash.as_deref(), Some(hash1.as_str()));
        assert_eq!(fs::read(vault.resolve(&stored_path)).unwrap(), b"day1-photo");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_validates_target_activity_and_all_paths_upfront_before_touching_disk_or_db() {
        let (root, mut vault) = setup_vault("triage-validate");
        let inbox = inbox_dir(&vault.root);
        let ok_file = inbox.join("valid.jpg");
        fs::write(&ok_file, b"valid-bytes").unwrap();

        // Missing activity rejected before touching inbox.
        let err = triage_inbox_to_activity(&mut vault, &["valid.jpg".to_string()], 9999)
            .err()
            .unwrap();
        assert!(err.contains("activity"));
        assert!(ok_file.is_file());

        // Invalid second path rejects the entire batch before moving the valid first file.
        let err = triage_inbox_to_unassigned(
            &mut vault,
            &["valid.jpg".to_string(), "../escape.jpg".to_string()],
        )
        .err()
        .unwrap();
        assert!(!err.is_empty());
        assert!(ok_file.is_file());

        let rows: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_detects_and_skips_blake3_duplicates_for_finder_dropped_files_and_same_batch() {
        let (root, mut vault) = setup_vault("triage-dups");
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let act =
            db::create_activity(&vault.conn, "Art", None, None, "2026-09-01", sem, None).unwrap();

        // Pre-populate Vault with one managed photo.
        let ext = root.join("ext");
        fs::create_dir_all(&ext).unwrap();
        let existing_src = ext.join("already.jpg");
        fs::write(&existing_src, b"already-in-vault-bytes").unwrap();
        let prepared = intake::prepare_intake(&[existing_src]).unwrap();
        intake::commit_activity_import(&mut vault, act, prepared).unwrap();

        // Simulate Finder drops directly into <vault>/inbox/:
        // 1. Exact duplicate of existing Vault photo
        // 2. Brand new photo
        // 3. Second copy of the brand new photo in the same batch
        let inbox = inbox_dir(&vault.root);
        let dup_vault = inbox.join("finder-dup.jpg");
        let fresh_1 = inbox.join("fresh-1.jpg");
        let fresh_dup = inbox.join("fresh-copy.jpg");
        fs::write(&dup_vault, b"already-in-vault-bytes").unwrap();
        fs::write(&fresh_1, b"brand-new-bytes").unwrap();
        fs::write(&fresh_dup, b"brand-new-bytes").unwrap();

        let outcome = triage_inbox_to_activity(
            &mut vault,
            &[
                "finder-dup.jpg".to_string(),
                "fresh-1.jpg".to_string(),
                "fresh-copy.jpg".to_string(),
            ],
            act,
        )
        .unwrap();

        assert_eq!(outcome.moved, 1);
        assert_eq!(outcome.duplicates_skipped, 2);
        assert_eq!(outcome.photo_ids.len(), 1);

        // Fresh photo moved; duplicates remain untouched in inbox/ (never silently deleted).
        assert!(!fresh_1.exists());
        assert!(dup_vault.is_file());
        assert!(fresh_dup.is_file());

        let total_photos: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        assert_eq!(total_photos, 2);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_rolls_back_all_moved_files_and_db_rows_on_mid_batch_failure() {
        let (root, mut vault) = setup_vault("triage-rollback");
        let inbox = inbox_dir(&vault.root);
        let sub = inbox.join("Event");
        fs::create_dir_all(&sub).unwrap();
        let p1 = sub.join("first.jpg");
        let p2 = sub.join("second.jpg");
        fs::write(&p1, b"first-bytes").unwrap();
        fs::write(&p2, b"second-bytes").unwrap();

        let mut call_count = 0usize;
        let err = triage_inbox_with_mover(
            &mut vault,
            &["Event/first.jpg".to_string(), "Event/second.jpg".to_string()],
            None,
            |src, dst, hash| {
                call_count += 1;
                if call_count == 2 {
                    return Err("Simulated cross-device move failure".to_string());
                }
                move_file_with_fallback(src, dst, hash)
            },
        )
        .err()
        .unwrap();
        assert!(err.contains("Simulated cross-device move failure"));

        // Both files are back in their original Inbox locations with intact contents.
        assert!(p1.is_file());
        assert!(p2.is_file());
        assert_eq!(fs::read(&p1).unwrap(), b"first-bytes");
        assert_eq!(fs::read(&p2).unwrap(), b"second-bytes");

        // SQLite has zero rows and assets/photos has no leftover folders.
        let count: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);

        let photos_dir = vault.root.join(ASSETS_DIR_NAME).join("photos");
        let leftover = if photos_dir.is_dir() {
            fs::read_dir(&photos_dir).unwrap().count()
        } else {
            0
        };
        assert_eq!(leftover, 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn move_file_copy_verify_remove_copies_verifies_and_removes_source() {
        let root = scratch_dir("copy-fallback");
        let src = root.join("src.jpg");
        let dst = root.join("dest").join("dst.jpg");
        fs::write(&src, b"cross-volume-bytes").unwrap();
        let hash = hash_file_blake3(&src).unwrap();

        move_file_copy_verify_remove(&src, &dst, &hash).unwrap();

        assert!(!src.exists());
        assert!(dst.is_file());
        assert_eq!(fs::read(&dst).unwrap(), b"cross-volume-bytes");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn triage_inbox_rejects_non_image_files_upfront() {
        let root = scratch_dir("triage-non-image");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();

        let note = inbox_dir(&vault.root).join("notes.txt");
        fs::write(&note, b"not an image").unwrap();

        let err = triage_inbox_to_unassigned(&mut vault, &["notes.txt".to_string()])
            .err()
            .unwrap();
        assert!(err.contains("supported image"), "{err}");
        assert!(note.is_file(), "rejected file must remain untouched");

        let count: i64 = vault
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);

        fs::remove_dir_all(&root).unwrap();
    }
}
