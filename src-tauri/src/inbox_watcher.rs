use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const INBOX_CHANGED_EVENT: &str = "inbox-changed";
pub const DEBOUNCE_WINDOW: Duration = Duration::from_millis(250);

/// Ignores access-only filesystem events so Finder previews or thumbnail reads
/// never cause unnecessary Inbox rescans.
pub fn should_process_event(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_))
}

/// Checks whether a callback belonging to `event_gen` is still current.
pub fn is_current_generation(active: &AtomicU64, event_gen: u64) -> bool {
    active.load(Ordering::SeqCst) == event_gen
}

/// Runs a debounced loop on `rx`, collapsing bursts arriving within `window`
/// into a single `on_fire` invocation, and suppressing emission if `active_gen`
/// has moved past `expected_gen`.
pub fn run_debounce_loop<F>(
    rx: mpsc::Receiver<()>,
    active_gen: Arc<AtomicU64>,
    expected_gen: u64,
    window: Duration,
    mut on_fire: F,
) where
    F: FnMut(),
{
    while rx.recv().is_ok() {
        loop {
            match rx.recv_timeout(window) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if is_current_generation(&active_gen, expected_gen) {
            on_fire();
        }
    }
}

struct ActiveWatch {
    _watcher: RecommendedWatcher,
}

/// Watches `<vault>/inbox/` recursively and emits debounced `inbox-changed`
/// events, guarded by an `AtomicU64` generation token so stale events never
/// leak after stopping or retargeting to a new Vault.
pub struct InboxWatcher {
    generation: Arc<AtomicU64>,
    active: Mutex<Option<ActiveWatch>>,
}

impl Default for InboxWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl InboxWatcher {
    pub fn new() -> Self {
        Self {
            generation: Arc::new(AtomicU64::new(0)),
            active: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut guard) = self.active.lock() {
            *guard = None;
        }
    }

    pub fn watch_dir(&self, dir: PathBuf, app: AppHandle) -> Result<(), String> {
        let next_gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;

        if let Ok(mut guard) = self.active.lock() {
            *guard = None;
        }

        if !dir.is_dir() {
            return Ok(());
        }

        let (tx, rx) = mpsc::channel::<()>();
        let debounce_gen = Arc::clone(&self.generation);
        let debounce_app = app.clone();
        thread::spawn(move || {
            run_debounce_loop(rx, debounce_gen, next_gen, DEBOUNCE_WINDOW, move || {
                let _ = debounce_app.emit(INBOX_CHANGED_EVENT, ());
            });
        });

        let callback_gen = Arc::clone(&self.generation);
        let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
            let Ok(event) = result else {
                return;
            };
            if !should_process_event(&event.kind) {
                return;
            }
            if !is_current_generation(&callback_gen, next_gen) {
                return;
            }
            let _ = tx.send(());
        })
        .map_err(|error| format!("Could not start Inbox watcher: {error}"))?;

        watcher
            .watch(&dir, RecursiveMode::Recursive)
            .map_err(|error| format!("Could not watch Inbox folder {}: {error}", dir.display()))?;

        if let Ok(mut guard) = self.active.lock() {
            *guard = Some(ActiveWatch { _watcher: watcher });
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, ModifyKind, RemoveKind};
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn should_process_event_ignores_access_and_accepts_mutations() {
        assert!(!should_process_event(&EventKind::Access(AccessKind::Any)));
        assert!(!should_process_event(&EventKind::Access(AccessKind::Read)));
        assert!(should_process_event(&EventKind::Create(CreateKind::File)));
        assert!(should_process_event(&EventKind::Modify(ModifyKind::Any)));
        assert!(should_process_event(&EventKind::Remove(RemoveKind::File)));
    }

    #[test]
    fn debounce_collapses_burst_and_respects_generation_token() {
        let active_gen = Arc::new(AtomicU64::new(1));
        let fires = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel();

        let thread_gen = Arc::clone(&active_gen);
        let thread_fires = Arc::clone(&fires);
        let handle = thread::spawn(move || {
            run_debounce_loop(rx, thread_gen, 1, Duration::from_millis(40), move || {
                thread_fires.fetch_add(1, Ordering::SeqCst);
            });
        });

        // Burst of 5 rapid events should collapse into 1 emission.
        for _ in 0..5 {
            tx.send(()).unwrap();
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(90));
        assert_eq!(fires.load(Ordering::SeqCst), 1);

        // Increment generation (simulating Vault switch or stop) mid-debounce:
        // stale event must NOT fire.
        tx.send(()).unwrap();
        active_gen.fetch_add(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(90));
        assert_eq!(fires.load(Ordering::SeqCst), 1);

        drop(tx);
        handle.join().unwrap();
    }
}
