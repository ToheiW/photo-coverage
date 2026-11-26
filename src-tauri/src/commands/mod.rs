pub(crate) mod activities;
pub(crate) mod backups;
pub(crate) mod faces;
pub(crate) mod photos;
pub(crate) mod reports;
pub(crate) mod semesters;
pub(crate) mod settings;
pub(crate) mod students;

use rusqlite::Connection;
use std::sync::Mutex;
use tauri::State;

pub struct Db(pub Mutex<Connection>);

type CmdResult<T> = Result<T, String>;

fn lock<'a>(state: &'a State<'_, Db>) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state
        .0
        .lock()
        .map_err(|_| "The database lock is poisoned.".to_string())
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
