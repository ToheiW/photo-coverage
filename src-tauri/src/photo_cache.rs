//! Shared, disposable caches for HEIC conversions: one for display previews,
//! one for face inference. Both are derived from photo files, so an entry can be
//! deleted at any time and is regenerated on demand.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// Drop cache entries untouched for this long. Rebuilding one is cheap.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A stable, filename-safe key for one photo path. Keyed by path rather than
/// contents, so two copies of the same picture stay distinct.
pub fn fingerprint(path: &Path) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in path.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// Deletes entries older than `max_age`, returning how many were removed.
///
/// A missing directory, unreadable entry or failed delete is ignored: the cache
/// is an optimisation, never a source of truth.
pub fn sweep(dir: &Path, max_age: Duration) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        let age = now.duration_since(modified).unwrap_or_default();
        if age >= max_age && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "photo-cache-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_file(dir: &Path, name: &str, age: Duration) {
        let path = dir.join(name);
        fs::write(&path, b"jpeg").unwrap();
        let when = SystemTime::now() - age;
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn sweep_removes_only_entries_past_the_age() {
        let dir = TempDir::new();
        let old = Duration::from_secs(40 * 24 * 60 * 60);
        write_file(&dir.0, "stale.jpg", old);
        write_file(&dir.0, "fresh.jpg", Duration::from_secs(60));

        assert_eq!(sweep(&dir.0, MAX_AGE), 1);
        assert!(!dir.0.join("stale.jpg").exists());
        assert!(dir.0.join("fresh.jpg").exists());
    }

    #[test]
    fn sweeping_twice_is_a_no_op() {
        let dir = TempDir::new();
        write_file(&dir.0, "stale.jpg", Duration::from_secs(40 * 24 * 60 * 60));

        assert_eq!(sweep(&dir.0, MAX_AGE), 1);
        assert_eq!(sweep(&dir.0, MAX_AGE), 0);
    }

    #[test]
    fn a_missing_cache_directory_is_fine() {
        let dir = TempDir::new();
        assert_eq!(sweep(&dir.0.join("absent"), MAX_AGE), 0);
    }

    #[test]
    fn the_fingerprint_separates_paths_and_stays_stable() {
        let one = fingerprint(Path::new("/photos/a.HEIC"));
        assert_eq!(one, fingerprint(Path::new("/photos/a.HEIC")));
        assert_ne!(one, fingerprint(Path::new("/photos/b.HEIC")));
        assert_eq!(one.len(), 16);
    }
}
