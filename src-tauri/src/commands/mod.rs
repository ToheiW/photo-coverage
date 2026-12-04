pub(crate) mod activities;
pub(crate) mod backups;
pub(crate) mod faces;
pub(crate) mod inbox;
pub(crate) mod photos;
pub(crate) mod reports;
pub(crate) mod semesters;
pub(crate) mod settings;
pub(crate) mod students;
pub(crate) mod unassigned;
pub(crate) mod vault;

use crate::vault::OpenedVault;
use rusqlite::Connection;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, RwLock};
use tauri::State;

pub struct Db {
    conn: Mutex<Option<OpenedVault>>,
    root: RwLock<Option<PathBuf>>,
}

impl Db {
    pub fn new(opened: Option<OpenedVault>) -> Self {
        let root = opened.as_ref().map(|vault| vault.root.clone());
        Self {
            conn: Mutex::new(opened),
            root: RwLock::new(root),
        }
    }

    /// Reads the active Vault root without contending with the SQLite
    /// connection mutex so `preview://` thumbnails and `list_inbox` never stall
    /// while write transactions or imports run.
    pub fn vault_root(&self) -> Option<PathBuf> {
        self.root.read().ok().and_then(|guard| guard.clone())
    }

    pub fn set_vault(&self, opened: Option<OpenedVault>) -> Result<(), String> {
        let next_root = opened.as_ref().map(|vault| vault.root.clone());
        {
            let mut conn_guard = self
                .conn
                .lock()
                .map_err(|_| "The database lock is poisoned.".to_string())?;
            *conn_guard = opened;
        }
        if let Ok(mut root_guard) = self.root.write() {
            *root_guard = next_root;
        }
        Ok(())
    }

    pub fn clear_vault(&self) -> Result<(), String> {
        self.set_vault(None)
    }

    pub fn with_conn<R>(&self, work: impl FnOnce(&Connection) -> R) -> Option<R> {
        let guard = self.conn.lock().ok()?;
        guard.as_ref().map(|opened| work(&opened.conn))
    }
}

pub(crate) struct ActiveVaultGuard<'a>(MutexGuard<'a, Option<OpenedVault>>);

impl ActiveVaultGuard<'_> {
    pub fn vault(&self) -> &OpenedVault {
        self.0
            .as_ref()
            .expect("ActiveVaultGuard is only created when a Vault is open")
    }

    pub fn vault_mut(&mut self) -> &mut OpenedVault {
        self.0
            .as_mut()
            .expect("ActiveVaultGuard is only created when a Vault is open")
    }

    pub fn root(&self) -> &Path {
        &self.vault().root
    }
}

impl Deref for ActiveVaultGuard<'_> {
    type Target = Connection;

    fn deref(&self) -> &Self::Target {
        &self.vault().conn
    }
}

impl DerefMut for ActiveVaultGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.vault_mut().conn
    }
}

type CmdResult<T> = Result<T, String>;

fn lock<'a>(state: &'a State<'_, Db>) -> Result<ActiveVaultGuard<'a>, String> {
    let guard = state
        .conn
        .lock()
        .map_err(|_| "The database lock is poisoned.".to_string())?;
    if guard.is_none() {
        return Err("No Vault is open.".to_string());
    }
    Ok(ActiveVaultGuard(guard))
}

fn sql_err(error: rusqlite::Error) -> String {
    error.to_string()
}

fn clean(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::init_new_vault;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn vault_root_is_readable_while_connection_mutex_is_held() {
        let root = std::env::temp_dir().join(format!(
            "checklist-db-rwlock-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let app_data = root.join("app-data");
        let vault_dir = root.join("Vault");
        let opened = init_new_vault(&app_data, &vault_dir).unwrap();
        let db = Db::new(Some(opened));

        // Hold the SQLite connection mutex while calling vault_root().
        let _conn_guard = db.conn.lock().unwrap();
        assert_eq!(db.vault_root(), Some(vault_dir.clone()));

        drop(_conn_guard);
        db.clear_vault().unwrap();
        assert_eq!(db.vault_root(), None);

        fs::remove_dir_all(&root).unwrap();
    }
}
