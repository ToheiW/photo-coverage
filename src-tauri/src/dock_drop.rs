use std::sync::Mutex;

pub const DOCK_DROP_EVENT: &str = "dock-drop";

#[derive(Default)]
struct DockDropState {
    frontend_ready: bool,
    pending: Vec<String>,
}

/// Buffers macOS Dock icon drops arriving during cold launch until the frontend
/// drains them once the Vault is ready; subsequent warm drops are returned
/// immediately for live emission.
#[derive(Default)]
pub struct DockDropBuffer {
    state: Mutex<DockDropState>,
}

impl DockDropBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records incoming dropped paths. Returns `None` while buffering during
    /// cold launch, or `Some(paths)` once the frontend is ready to receive
    /// live `dock-drop` events.
    pub fn push_paths(&self, paths: Vec<String>) -> Option<Vec<String>> {
        let cleaned: Vec<String> = paths
            .into_iter()
            .filter(|path| !path.trim().is_empty())
            .collect();
        if cleaned.is_empty() {
            return None;
        }
        let Ok(mut guard) = self.state.lock() else {
            return None;
        };
        if guard.frontend_ready {
            Some(cleaned)
        } else {
            guard.pending.extend(cleaned);
            None
        }
    }

    /// Marks the frontend ready and drains all cold-launch buffered paths.
    pub fn take_pending(&self) -> Vec<String> {
        let Ok(mut guard) = self.state.lock() else {
            return Vec::new();
        };
        guard.frontend_ready = true;
        std::mem::take(&mut guard.pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_cold_launch_drops_until_drained_then_emits_warm_drops_live() {
        let buffer = DockDropBuffer::new();

        // Cold launch drops arrive before frontend mounts.
        assert_eq!(
            buffer.push_paths(vec!["/Desktop/a.jpg".to_string()]),
            None
        );
        assert_eq!(
            buffer.push_paths(vec![
                "/Desktop/Field Trip".to_string(),
                "   ".to_string()
            ]),
            None
        );

        // Frontend becomes ready and drains pending drops once.
        assert_eq!(
            buffer.take_pending(),
            vec![
                "/Desktop/a.jpg".to_string(),
                "/Desktop/Field Trip".to_string(),
            ]
        );
        assert_eq!(buffer.take_pending(), Vec::<String>::new());

        // Subsequent warm drops pass through immediately for live emission.
        assert_eq!(
            buffer.push_paths(vec!["/Desktop/warm.jpg".to_string()]),
            Some(vec!["/Desktop/warm.jpg".to_string()])
        );
        assert_eq!(buffer.take_pending(), Vec::<String>::new());
    }
}
