pub mod inbox;
pub mod intake;
pub mod media;
pub mod migration;
pub mod photos;
pub mod unassigned;

use crate::{backup, db};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const VAULT_DB_NAME: &str = "vault.db";
pub const INBOX_DIR_NAME: &str = "inbox";
pub const ASSETS_DIR_NAME: &str = "assets";
pub const CONFIG_FILE_NAME: &str = "vault.json";
pub const LEGACY_DB_NAME: &str = "checklist.db";

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

/// Injected OS Trash seam so tests verify Trash calls without touching the host OS Trash.
pub trait TrashAdapter: Send + Sync {
    fn trash(&self, path: &Path) -> Result<(), String>;
}

pub struct OsTrashAdapter;

impl TrashAdapter for OsTrashAdapter {
    fn trash(&self, path: &Path) -> Result<(), String> {
        trash::delete(path).map_err(|error| format!("Could not move to Trash: {error}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultConfig {
    pub vault_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultDiscovery {
    Ready { vault_path: PathBuf },
    MissingVault { configured_path: PathBuf },
    NeedsMigration { legacy_db_path: PathBuf },
    NeedsSetup,
}

pub struct OpenedVault {
    pub root: PathBuf,
    pub db_path: PathBuf,
    pub conn: Connection,
}

impl OpenedVault {
    pub fn resolve(&self, stored: &str) -> PathBuf {
        resolve_path(&self.root, stored)
    }

    pub fn resolve_optional(&self, stored: Option<String>) -> Option<String> {
        resolve_optional_path(&self.root, stored)
    }
}

pub fn config_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(CONFIG_FILE_NAME)
}

pub fn read_config(app_data_dir: &Path) -> Result<Option<VaultConfig>, String> {
    let path = config_path(app_data_dir);
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("Could not read Vault configuration: {error}"))?;
    let config: VaultConfig = serde_json::from_str(&raw)
        .map_err(|error| format!("Vault configuration is damaged: {error}"))?;
    Ok(Some(config))
}

pub fn write_config(app_data_dir: &Path, vault_path: &Path) -> Result<(), String> {
    fs::create_dir_all(app_data_dir)
        .map_err(|error| format!("Could not create app data folder: {error}"))?;
    let config = VaultConfig {
        vault_path: vault_path.to_path_buf(),
    };
    let json = serde_json::to_string_pretty(&config)
        .map_err(|error| format!("Could not serialise Vault configuration: {error}"))?;
    let target = config_path(app_data_dir);
    let staged = app_data_dir.join(format!("{CONFIG_FILE_NAME}.{}.tmp", std::process::id()));
    fs::write(&staged, json)
        .map_err(|error| format!("Could not write Vault configuration: {error}"))?;
    fs::rename(&staged, &target)
        .map_err(|error| format!("Could not save Vault configuration: {error}"))?;
    Ok(())
}

/// Inspects OS app data to determine the startup Vault state without mutating disk.
pub fn discover(app_data_dir: &Path) -> Result<VaultDiscovery, String> {
    if let Some(config) = read_config(app_data_dir)? {
        let db_path = config.vault_path.join(VAULT_DB_NAME);
        let readable = config.vault_path.is_dir()
            && fs::read_dir(&config.vault_path).is_ok()
            && db_path.is_file()
            && is_sqlite_file(&db_path);
        if readable {
            return Ok(VaultDiscovery::Ready {
                vault_path: config.vault_path,
            });
        }
        return Ok(VaultDiscovery::MissingVault {
            configured_path: config.vault_path,
        });
    }

    let legacy_db = app_data_dir.join(LEGACY_DB_NAME);
    if legacy_db.is_file() {
        return Ok(VaultDiscovery::NeedsMigration {
            legacy_db_path: legacy_db,
        });
    }

    Ok(VaultDiscovery::NeedsSetup)
}

/// Creates a new self-contained Vault at `vault_dir` (`vault.db`, `inbox/`, `assets/`)
/// and records it in the pointer config.
pub fn init_new_vault(app_data_dir: &Path, vault_dir: &Path) -> Result<OpenedVault, String> {
    validate_new_vault_location(app_data_dir, vault_dir)?;
    let db_path = vault_dir.join(VAULT_DB_NAME);
    if db_path.exists() {
        return Err(
            "That folder already contains a Vault. Choose Open existing Vault instead.".to_string(),
        );
    }

    fs::create_dir_all(vault_dir)
        .map_err(|error| format!("Could not create the Vault folder: {error}"))?;
    ensure_vault_dirs(vault_dir)?;

    let conn = db::connect(&db_path)
        .map_err(|error| format!("Could not create the Vault database: {error}"))?;
    db::migrate(&conn)
        .map_err(|error| format!("Could not initialise the Vault database: {error}"))?;

    write_config(app_data_dir, vault_dir)?;

    Ok(OpenedVault {
        root: vault_dir.to_path_buf(),
        db_path,
        conn,
    })
}

/// Validates that `vault_dir` is a safe destination for creating or migrating a
/// new Vault: must be absolute, not a file, not inside or containing
/// `app_data_dir`, and not nested inside an existing Vault.
pub(crate) fn validate_new_vault_location(
    app_data_dir: &Path,
    vault_dir: &Path,
) -> Result<(), String> {
    if !vault_dir.is_absolute() {
        return Err("Choose an absolute folder path for the Vault.".to_string());
    }
    if vault_dir.exists() && !vault_dir.is_dir() {
        return Err("Choose a folder for the Vault, not a file.".to_string());
    }

    let norm_vault = normalize_for_comparison(vault_dir);
    let norm_app_data = normalize_for_comparison(app_data_dir);
    if norm_vault == norm_app_data
        || norm_vault.starts_with(&norm_app_data)
        || norm_app_data.starts_with(&norm_vault)
    {
        return Err(
            "Choose a Vault folder outside Photo Coverage's application data folder.".to_string(),
        );
    }

    let mut ancestor = norm_vault.parent();
    while let Some(dir) = ancestor {
        if dir.join(VAULT_DB_NAME).is_file() {
            return Err("Cannot create a Vault inside another Vault folder.".to_string());
        }
        ancestor = dir.parent();
    }

    Ok(())
}

fn normalize_for_comparison(path: &Path) -> PathBuf {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else {
            break;
        };
        tail.push(name);
        let Some(parent) = existing.parent() else {
            break;
        };
        existing = parent.to_path_buf();
    }
    let mut base = fs::canonicalize(&existing).unwrap_or(existing);
    for segment in tail.into_iter().rev() {
        base.push(segment);
    }
    base
}

/// Opens an existing Vault folder, ensuring `inbox/` and `assets/` exist,
/// taking a pre-migration snapshot if needed, migrating schema, and saving pointer config.
pub fn open_existing_vault(
    app_data_dir: &Path,
    vault_dir: &Path,
    pre_migration_dir: Option<&Path>,
) -> Result<OpenedVault, String> {
    if !vault_dir.is_dir() {
        return Err("That Vault folder could not be found.".to_string());
    }
    let db_path = vault_dir.join(VAULT_DB_NAME);
    if !db_path.is_file() || !is_sqlite_file(&db_path) {
        return Err(
            "That folder does not contain a valid Photo Coverage Vault (vault.db).".to_string(),
        );
    }

    ensure_vault_dirs(vault_dir)?;

    let conn = db::connect(&db_path)
        .map_err(|error| format!("Could not open the Vault database: {error}"))?;

    if let Some(dir) = pre_migration_dir {
        if db::needs_migration(&conn).unwrap_or(false) {
            if let Err(error) = backup::write_snapshot(&conn, dir) {
                eprintln!("Could not back up before migrating: {error}");
            }
        }
    }

    db::migrate(&conn)
        .map_err(|error| format!("Could not migrate the Vault database: {error}"))?;

    write_config(app_data_dir, vault_dir)?;

    Ok(OpenedVault {
        root: vault_dir.to_path_buf(),
        db_path,
        conn,
    })
}

/// Replaces `vault.db` in place from `source` after taking a safety snapshot,
/// leaving all managed files in `assets/` and `inbox/` untouched.
///
/// Advances `sqlite_sequence` past any preserved post-snapshot ID-scoped
/// directories on disk so future imports never collide with preserved files,
/// and backfills missing `content_hash` values for existing managed photos.
pub fn restore_backup_in_place(
    vault: &mut OpenedVault,
    source: &Path,
    backup_dir: &Path,
) -> Result<(), String> {
    let safety = backup::write_snapshot(&vault.conn, backup_dir)?;
    if let Err(error) = backup::restore_into(source, &mut vault.conn) {
        let _ = backup::restore_into(&safety, &mut vault.conn);
        return Err(error);
    }
    db::migrate(&vault.conn).map_err(|error| error.to_string())?;
    db::reset_all_analysis(&vault.conn).map_err(|error| error.to_string())?;

    let max_photo_dir = max_numeric_subdir(&vault.root.join(ASSETS_DIR_NAME).join("photos"));
    advance_sqlite_sequence(&vault.conn, "photos", max_photo_dir)?;
    let max_enrolment_dir = max_numeric_subdir(&vault.root.join(ASSETS_DIR_NAME).join("enrolments"));
    advance_sqlite_sequence(&vault.conn, "faces", max_enrolment_dir)?;

    backfill_missing_content_hashes(vault)?;
    Ok(())
}

fn max_numeric_subdir(dir: &Path) -> i64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str()?.parse::<i64>().ok())
        .filter(|&id| id > 0)
        .max()
        .unwrap_or(0)
}

fn advance_sqlite_sequence(conn: &Connection, table: &str, min_seq: i64) -> Result<(), String> {
    if min_seq <= 0 {
        return Ok(());
    }
    let current_max: i64 = conn
        .query_row(
            &format!("SELECT COALESCE(MAX(id), 0) FROM {table}"),
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let target = min_seq.max(current_max);
    let updated = conn
        .execute(
            "UPDATE sqlite_sequence SET seq = MAX(seq, ?2) WHERE name = ?1",
            rusqlite::params![table, target],
        )
        .map_err(|error| error.to_string())?;
    if updated == 0 {
        conn.execute(
            "INSERT INTO sqlite_sequence (name, seq) VALUES (?1, ?2)",
            rusqlite::params![table, target],
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn backfill_missing_content_hashes(vault: &OpenedVault) -> Result<(), String> {
    let rows: Vec<(i64, String)> = {
        let mut stmt = vault
            .conn
            .prepare("SELECT id, path FROM photos WHERE content_hash IS NULL")
            .map_err(|error| error.to_string())?;
        let mapped = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| error.to_string())?;
        mapped
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };
    for (id, stored) in rows {
        if !is_managed_asset_path(&stored, &["photos"]) {
            continue;
        }
        let abs = vault.resolve(&stored);
        if abs.is_file() {
            if let Ok(hash) = intake::hash_file_blake3_allow_symlinks(&abs) {
                vault
                    .conn
                    .execute(
                        "UPDATE photos SET content_hash = ?1 WHERE id = ?2",
                        rusqlite::params![hash, id],
                    )
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

/// Resolves a stored database path against `vault_root`.
/// Legacy absolute paths are returned as-is; relative paths are joined onto `vault_root`.
pub fn resolve_path(vault_root: &Path, stored: &str) -> PathBuf {
    let path = Path::new(stored);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        vault_root.join(path)
    }
}

pub fn resolve_optional_path(vault_root: &Path, stored: Option<String>) -> Option<String> {
    stored.map(|value| resolve_path(vault_root, &value).to_string_lossy().into_owned())
}

/// Resolves a path requested through `preview://` or clipboard copy.
/// Absolute paths are tolerated (for legacy rows and unsaved picks);
/// relative paths must be safe (no `..`, backslashes, leading `/`, or null bytes)
/// and are resolved against the active Vault root.
pub fn resolve_preview_path(vault_root: Option<&Path>, requested: &str) -> Result<PathBuf, String> {
    if requested.is_empty() || requested.contains('\0') {
        return Err("Invalid photo path.".to_string());
    }
    let path = Path::new(requested);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    if requested.contains('\\') || requested.starts_with('/') {
        return Err("Invalid relative photo path.".to_string());
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            _ => return Err("Invalid relative photo path.".to_string()),
        }
    }
    let root = vault_root.ok_or_else(|| "No Vault is open.".to_string())?;
    Ok(root.join(path))
}

/// Converts an absolute path inside `vault_root` to a portable forward-slash relative path.
pub fn to_vault_relative(vault_root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(vault_root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// Returns true iff `stored` is a safe vault-relative path inside one of the
/// specified `assets/<namespace>/...` namespaces.
pub fn is_managed_asset_path(stored: &str, namespaces: &[&str]) -> bool {
    if stored.is_empty() || stored.contains('\0') || stored.contains('\\') || stored.starts_with('/')
    {
        return false;
    }
    let path = Path::new(stored);
    if path.is_absolute() {
        return false;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy()),
            _ => return false,
        }
    }
    parts.len() >= 4
        && parts[0] == ASSETS_DIR_NAME
        && namespaces.contains(&parts[1].as_ref())
}

/// Removes empty ancestor directories starting at `start_dir` walking upward,
/// stopping strictly before `stop_at` (never removing `stop_at` itself).
pub fn prune_empty_ancestors(start_dir: Option<&Path>, stop_at: &Path) {
    let canon_stop = fs::canonicalize(stop_at).unwrap_or_else(|_| stop_at.to_path_buf());
    let mut current = start_dir.map(Path::to_path_buf);

    while let Some(dir) = current {
        let canon_dir = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if canon_dir == canon_stop || !canon_dir.starts_with(&canon_stop) {
            break;
        }
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}

/// Sanitizes a single filename or folder segment by stripping path separators
/// and null bytes, falling back to `fallback` when the result is empty or `.`/`..`.
pub fn sanitize_path_name(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|&c| c != '/' && c != '\\' && c != '\0')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn ensure_vault_dirs(vault_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(vault_dir.join(INBOX_DIR_NAME))
        .map_err(|error| format!("Could not create Vault inbox folder: {error}"))?;
    fs::create_dir_all(vault_dir.join(ASSETS_DIR_NAME))
        .map_err(|error| format!("Could not create Vault assets folder: {error}"))?;
    Ok(())
}

fn is_sqlite_file(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    file.read_exact(&mut header).is_ok() && &header == SQLITE_MAGIC
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rusqlite::params;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    pub struct FakeTrashAdapter {
        pub trashed: Mutex<Vec<PathBuf>>,
    }

    impl FakeTrashAdapter {
        pub fn new() -> Self {
            Self {
                trashed: Mutex::new(Vec::new()),
            }
        }

        pub fn paths(&self) -> Vec<PathBuf> {
            self.trashed.lock().unwrap().clone()
        }
    }

    impl TrashAdapter for FakeTrashAdapter {
        fn trash(&self, path: &Path) -> Result<(), String> {
            if !path.exists() {
                return Err(format!("Path does not exist: {}", path.display()));
            }
            if path.is_dir() {
                fs::remove_dir_all(path).map_err(|e| e.to_string())?;
            } else {
                fs::remove_file(path).map_err(|e| e.to_string())?;
            }
            self.trashed.lock().unwrap().push(path.to_path_buf());
            Ok(())
        }
    }

    fn scratch_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "checklist-vault-{}-{id}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discover_returns_needs_setup_when_unconfigured_and_no_legacy_db() {
        let root = scratch_dir("needs-setup");
        let app_data = root.join("app-data");
        fs::create_dir_all(&app_data).unwrap();

        assert_eq!(discover(&app_data).unwrap(), VaultDiscovery::NeedsSetup);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn discover_detects_legacy_db_as_needs_migration_without_modifying_it() {
        let root = scratch_dir("needs-migration");
        let app_data = root.join("app-data");
        fs::create_dir_all(&app_data).unwrap();
        let legacy_db = app_data.join(LEGACY_DB_NAME);
        let conn = db::connect(&legacy_db).unwrap();
        db::migrate(&conn).unwrap();
        conn.execute("INSERT INTO students (name) VALUES ('Ada')", [])
            .unwrap();
        drop(conn);

        assert_eq!(
            discover(&app_data).unwrap(),
            VaultDiscovery::NeedsMigration {
                legacy_db_path: legacy_db.clone()
            }
        );
        // Legacy DB remains intact and no pointer config was written.
        assert!(legacy_db.is_file());
        assert!(!config_path(&app_data).exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn init_new_vault_creates_layout_and_pointer_config() {
        let root = scratch_dir("init-new");
        let app_data = root.join("app-data");
        let vault_dir = root.join("My Vault");

        let opened = init_new_vault(&app_data, &vault_dir).unwrap();
        assert_eq!(opened.root, vault_dir);
        assert!(vault_dir.join(VAULT_DB_NAME).is_file());
        assert!(vault_dir.join(INBOX_DIR_NAME).is_dir());
        assert!(vault_dir.join(ASSETS_DIR_NAME).is_dir());
        assert_eq!(
            discover(&app_data).unwrap(),
            VaultDiscovery::Ready {
                vault_path: vault_dir.clone()
            }
        );

        // Refuses to overwrite an existing Vault.
        let err = init_new_vault(&app_data, &vault_dir).err().unwrap();
        assert!(err.contains("already contains a Vault"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn discover_reports_missing_vault_when_configured_folder_is_gone() {
        let root = scratch_dir("missing-vault");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Relocated Vault");

        let opened = init_new_vault(&app_data, &vault_dir).unwrap();
        drop(opened);
        fs::remove_dir_all(&vault_dir).unwrap();

        assert_eq!(
            discover(&app_data).unwrap(),
            VaultDiscovery::MissingVault {
                configured_path: vault_dir.clone()
            }
        );
        // Must NOT silently recreate the missing Vault folder or database.
        assert!(!vault_dir.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn open_existing_vault_validates_db_ensures_subdirs_and_updates_config() {
        let root = scratch_dir("open-existing");
        let app_data = root.join("app-data");
        let empty_dir = root.join("not-a-vault");
        fs::create_dir_all(&empty_dir).unwrap();

        let err = open_existing_vault(&app_data, &empty_dir, None).err().unwrap();
        assert!(err.contains("vault.db"));

        // Create a real Vault, remove inbox/assets, and reopen to verify they are restored.
        let vault_dir = root.join("Real Vault");
        let opened = init_new_vault(&app_data, &vault_dir).unwrap();
        opened
            .conn
            .execute("INSERT INTO students (name) VALUES ('Grace')", [])
            .unwrap();
        drop(opened);
        fs::remove_dir_all(vault_dir.join(INBOX_DIR_NAME)).unwrap();
        fs::remove_dir_all(vault_dir.join(ASSETS_DIR_NAME)).unwrap();

        let reopened = open_existing_vault(&app_data, &vault_dir, None).unwrap();
        assert!(vault_dir.join(INBOX_DIR_NAME).is_dir());
        assert!(vault_dir.join(ASSETS_DIR_NAME).is_dir());
        let count: i64 = reopened
            .conn
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn resolve_path_handles_vault_relative_and_legacy_absolute_paths() {
        let root = Path::new("/Users/teacher/My Vault");
        assert_eq!(
            resolve_path(root, "assets/photos/42/IMG_001.jpg"),
            PathBuf::from("/Users/teacher/My Vault/assets/photos/42/IMG_001.jpg")
        );
        assert_eq!(
            resolve_path(root, "/Users/teacher/Desktop/legacy.jpg"),
            PathBuf::from("/Users/teacher/Desktop/legacy.jpg")
        );
        assert_eq!(
            to_vault_relative(root, Path::new("/Users/teacher/My Vault/assets/photos/42/IMG_001.jpg")),
            Some("assets/photos/42/IMG_001.jpg".to_string())
        );
    }

    #[test]
    fn resolve_preview_path_rejects_traversal_and_accepts_relative_or_absolute() {
        let root = Path::new("/Users/teacher/My Vault");
        assert_eq!(
            resolve_preview_path(Some(root), "assets/photos/1/a.jpg").unwrap(),
            PathBuf::from("/Users/teacher/My Vault/assets/photos/1/a.jpg")
        );
        assert_eq!(
            resolve_preview_path(Some(root), "/tmp/legacy.jpg").unwrap(),
            PathBuf::from("/tmp/legacy.jpg")
        );
        assert!(resolve_preview_path(Some(root), "../secret.jpg").is_err());
        assert!(resolve_preview_path(Some(root), "assets/../../secret.jpg").is_err());
        assert!(resolve_preview_path(Some(root), "assets\\a.jpg").is_err());
        assert!(resolve_preview_path(None, "assets/photos/1/a.jpg").is_err());
    }

    #[test]
    fn fake_trash_adapter_records_paths_and_removes_targets() {
        let root = scratch_dir("trash-adapter");
        let file = root.join("photo.jpg");
        fs::write(&file, b"jpeg").unwrap();

        let adapter = FakeTrashAdapter::new();
        adapter.trash(&file).unwrap();

        assert!(!file.exists());
        assert_eq!(adapter.paths(), vec![file]);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn restore_replaces_vault_db_without_deleting_managed_assets_or_inbox_files() {
        let root = scratch_dir("restore-preserves-files");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let backups_dir = root.join("Photo Coverage Backups");

        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();
        vault
            .conn
            .execute("INSERT INTO students (name) VALUES ('Ada')", [])
            .unwrap();
        let snap = backup::write_snapshot(&vault.conn, &backups_dir).unwrap();

        // Add another student and managed files in assets/ and inbox/ after the snapshot.
        vault
            .conn
            .execute("INSERT INTO students (name) VALUES ('Later')", [])
            .unwrap();
        let asset_dir = vault_dir.join(ASSETS_DIR_NAME).join("photos").join("99");
        fs::create_dir_all(&asset_dir).unwrap();
        let asset_file = asset_dir.join("new.jpg");
        fs::write(&asset_file, b"managed-photo").unwrap();
        let inbox_file = vault_dir.join(INBOX_DIR_NAME).join("inbox_sample.jpg");
        fs::write(&inbox_file, b"inbox-photo").unwrap();

        restore_backup_in_place(&mut vault, &snap, &backups_dir).unwrap();

        // Live database restored to the snapshot.
        let names: Vec<String> = vault
            .conn
            .prepare("SELECT name FROM students ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(names, vec!["Ada".to_string()]);

        // Managed files in assets/ and inbox/ remain completely untouched on disk.
        assert!(asset_file.is_file());
        assert!(inbox_file.is_file());
        assert_eq!(fs::read(&asset_file).unwrap(), b"managed-photo");
        assert_eq!(fs::read(&inbox_file).unwrap(), b"inbox-photo");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_file_hydration_flags_exists_false_without_crashing() {
        let root = scratch_dir("missing-hydration");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let vault = init_new_vault(&app_data, &vault_dir).unwrap();

        let existing_rel = "assets/photos/1/present.jpg";
        let existing_abs = vault.resolve(existing_rel);
        fs::create_dir_all(existing_abs.parent().unwrap()).unwrap();
        fs::write(&existing_abs, b"ok").unwrap();

        let missing_rel = "assets/photos/2/gone.jpg";

        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let act = db::create_activity(&vault.conn, "Trip", None, None, "2026-09-01", sem, None)
            .unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act, existing_rel],
            )
            .unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, ?2)",
                params![act, missing_rel],
            )
            .unwrap();

        let rows: Vec<(String, bool)> = vault
            .conn
            .prepare("SELECT path FROM photos WHERE activity_id = ?1 ORDER BY id")
            .unwrap()
            .query_map(params![act], |row| {
                let stored: String = row.get(0)?;
                let resolved = vault.resolve(&stored);
                Ok((resolved.to_string_lossy().into_owned(), resolved.is_file()))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();

        assert_eq!(rows.len(), 2);
        assert!(rows[0].1);
        assert!(!rows[1].1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn init_new_vault_rejects_relative_app_data_and_nested_vault_paths() {
        let root = scratch_dir("dangerous-paths");
        let app_data = root.join("app-data");
        fs::create_dir_all(&app_data).unwrap();

        // Relative path rejected.
        let rel_err = init_new_vault(&app_data, Path::new("relative-vault"))
            .err()
            .unwrap();
        assert!(rel_err.contains("absolute"), "{rel_err}");

        // Path equal to or inside app_data_dir rejected.
        let inside_err = init_new_vault(&app_data, &app_data.join("nested-vault"))
            .err()
            .unwrap();
        assert!(inside_err.contains("application data"), "{inside_err}");

        // Path containing app_data_dir rejected.
        let parent_err = init_new_vault(&app_data, &root).err().unwrap();
        assert!(parent_err.contains("application data"), "{parent_err}");

        // Vault nested inside an existing Vault rejected.
        let outer_vault = root.join("OuterVault");
        let _opened = init_new_vault(&app_data, &outer_vault).unwrap();
        let nested_err = init_new_vault(&app_data, &outer_vault.join("sub").join("InnerVault"))
            .err()
            .unwrap();
        assert!(nested_err.contains("another Vault"), "{nested_err}");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn restore_advances_sqlite_sequence_past_preserved_assets_and_backfills_content_hash() {
        let root = scratch_dir("restore-seq-and-hash");
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let backups_dir = root.join("Backups");

        let mut vault = init_new_vault(&app_data, &vault_dir).unwrap();
        vault
            .conn
            .execute("INSERT INTO semesters (name) VALUES ('Spring 2026')", [])
            .unwrap();
        let sem = vault.conn.last_insert_rowid();
        let act = db::create_activity(&vault.conn, "Trip", None, None, "2026-09-01", sem, None)
            .unwrap();

        // Insert photo #1 with content_hash = NULL (as in a pre-v5 backup) and file on disk.
        let p1_rel = "assets/photos/1/before.jpg";
        let p1_abs = vault.resolve(p1_rel);
        fs::create_dir_all(p1_abs.parent().unwrap()).unwrap();
        fs::write(&p1_abs, b"before-snapshot-bytes").unwrap();
        vault
            .conn
            .execute(
                "INSERT INTO photos (id, activity_id, path, content_hash) VALUES (1, ?1, ?2, NULL)",
                params![act, p1_rel],
            )
            .unwrap();

        let snap = backup::write_snapshot(&vault.conn, &backups_dir).unwrap();

        // Simulate post-snapshot preserved photo #42 and enrolment #17 on disk.
        let preserved_photo = vault_dir
            .join(ASSETS_DIR_NAME)
            .join("photos")
            .join("42")
            .join("later.jpg");
        fs::create_dir_all(preserved_photo.parent().unwrap()).unwrap();
        fs::write(&preserved_photo, b"later-photo").unwrap();

        let preserved_enrol = vault_dir
            .join(ASSETS_DIR_NAME)
            .join("enrolments")
            .join("17")
            .join("face.jpg");
        fs::create_dir_all(preserved_enrol.parent().unwrap()).unwrap();
        fs::write(&preserved_enrol, b"later-enrol").unwrap();

        restore_backup_in_place(&mut vault, &snap, &backups_dir).unwrap();

        // Next inserted photo must have id > 42, never colliding with preserved assets/photos/42/.
        vault
            .conn
            .execute(
                "INSERT INTO photos (activity_id, path) VALUES (?1, 'assets/photos/next/new.jpg')",
                params![act],
            )
            .unwrap();
        let next_photo_id = vault.conn.last_insert_rowid();
        assert!(
            next_photo_id > 42,
            "expected next photo id > 42, got {next_photo_id}"
        );

        // Next inserted face must have id > 17.
        let student_id: i64 = {
            vault
                .conn
                .execute("INSERT INTO students (name) VALUES ('Ada')", [])
                .unwrap();
            vault.conn.last_insert_rowid()
        };
        vault
            .conn
            .execute(
                "INSERT INTO faces (student_id, box_x, box_y, box_w, box_h, score, model)
                 VALUES (?1, 0.1, 0.1, 0.2, 0.2, 0.9, 'm1')",
                params![student_id],
            )
            .unwrap();
        let next_face_id = vault.conn.last_insert_rowid();
        assert!(
            next_face_id > 17,
            "expected next face id > 17, got {next_face_id}"
        );

        // Restored photo #1 had its missing content_hash backfilled.
        let hash: Option<String> = vault
            .conn
            .query_row("SELECT content_hash FROM photos WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            hash.as_deref(),
            Some(intake::hash_file_blake3(&p1_abs).unwrap().as_str())
        );

        fs::remove_dir_all(&root).unwrap();
    }
}
