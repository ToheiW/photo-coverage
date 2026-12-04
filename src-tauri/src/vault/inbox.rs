use crate::vault::intake::{
    self, classify_filename, copy_and_verify, hash_file_blake3, load_existing_hashes,
    sanitize_filename, ImportSummary, IntakeKind,
};
use crate::vault::{OpenedVault, TrashAdapter, INBOX_DIR_NAME};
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
/// Loose root files are ordered newest-first; subfolder items preserve their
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
    let cleaned: String = name
        .chars()
        .filter(|&c| c != '/' && c != '\\' && c != '\0')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "Folder".to_string()
    } else {
        trimmed.to_string()
    }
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
pub fn import_to_inbox(vault: &OpenedVault, inputs: &[PathBuf]) -> Result<ImportSummary, String> {
    let inbox_root = inbox_dir(&vault.root);
    fs::create_dir_all(&inbox_root)
        .map_err(|error| format!("Could not prepare Inbox folder: {error}"))?;

    let (candidates, non_images_skipped) = collect_inbox_candidates(inputs);

    let mut existing_hashes = load_existing_hashes(&vault.conn)?;
    for existing in scan_inbox(&vault.root)? {
        if let Ok(hash) = hash_file_blake3(Path::new(&existing.path)) {
            existing_hashes.insert(hash);
        }
    }

    let canon_vault = fs::canonicalize(&vault.root).unwrap_or_else(|_| vault.root.clone());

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

/// Removes empty ancestor directories starting at `start_dir` walking upward,
/// stopping strictly before `inbox_root` (never removing `inbox/` itself).
pub fn prune_empty_inbox_ancestors(inbox_root: &Path, start_dir: Option<&Path>) {
    let canon_inbox = fs::canonicalize(inbox_root).unwrap_or_else(|_| inbox_root.to_path_buf());
    let mut current = start_dir.map(Path::to_path_buf);

    while let Some(dir) = current {
        let canon_dir = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if canon_dir == canon_inbox || !canon_dir.starts_with(&canon_inbox) {
            break;
        }
        let is_empty = fs::read_dir(&dir)
            .ok()
            .and_then(|mut entries| entries.next())
            .is_none();
        if !is_empty {
            break;
        }
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}

#[allow(dead_code)]
pub fn is_supported_inbox_image(path: &Path) -> bool {
    intake::is_supported_image(path)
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
}
