//! Filesystem watcher for detecting external GXT / audit changes on disk.

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

pub struct FileWatcher {
    _watcher: Option<RecommendedWatcher>,
    rx: Option<Receiver<notify::Result<Event>>>,
    pub suppress_next: bool,
}

pub enum WatchPoll {
    None,
    ExternalChange,
}

impl FileWatcher {
    pub fn new() -> Self {
        Self {
            _watcher: None,
            rx: None,
            suppress_next: false,
        }
    }

    pub fn watch_parent_of(&mut self, path: &Path) {
        let (tx, rx) = mpsc::channel();
        if let Ok(mut watcher) = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        }) {
            if let Some(parent) = path.parent() {
                if watcher.watch(parent, RecursiveMode::NonRecursive).is_ok() {
                    self._watcher = Some(watcher);
                    self.rx = Some(rx);
                    return;
                }
            }
        }
        self._watcher = None;
        self.rx = None;
    }

    pub fn poll(&mut self, current_path: Option<&Path>) -> WatchPoll {
        let (Some(rx), Some(path)) = (&self.rx, current_path) else {
            return WatchPoll::None;
        };
        let file_name = path.file_name().map(|n| n.to_os_string());
        let changes_name = file_name
            .as_ref()
            .map(|n| format!("{}.changes.json", n.to_string_lossy()));

        let mut external_change = false;
        while let Ok(ev_res) = rx.try_recv() {
            if let Ok(ev) = ev_res {
                for p in &ev.paths {
                    let name = p.file_name().map(|n| n.to_os_string());
                    if name == file_name
                        || name
                            .as_ref()
                            .is_some_and(|n| changes_name.as_deref() == Some(&n.to_string_lossy()))
                    {
                        external_change = true;
                    }
                }
            }
        }

        if external_change {
            if self.suppress_next {
                self.suppress_next = false;
                return WatchPoll::None;
            }
            return WatchPoll::ExternalChange;
        }
        WatchPoll::None
    }
}
