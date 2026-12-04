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
use std::sync::{Mutex, MutexGuard};
use tauri::State;

pub struct Db(pub Mutex<Option<OpenedVault>>);

impl Db {
    pub fn vault_root(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|vault| vault.root.clone()))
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
        .0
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
