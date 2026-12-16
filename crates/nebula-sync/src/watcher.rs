//! Debounced file watching for one opted-in folder.
//!
//! The watcher only says *where* something may have changed. The scanner
//! decides *what* changed by comparing the disk with the index, so a missed,
//! duplicated or reordered event can never corrupt state: at worst it delays
//! a change until the next scan. For the same reason, the caller must also
//! run a periodic full rescan, because OS watchers can drop events.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify_debouncer_full::notify::{self, EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache};

/// How long to wait for a burst of events to settle before reporting it.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(500);

/// File-name prefix of Nebula's own in-progress downloads. Changes to these
/// are never reported, so applying a download can't trigger a sync loop.
pub const TEMP_PREFIX: &str = ".nebula-tmp-";

/// What the watcher reports to its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchEvent {
    /// Paths, relative to the folder root, where something changed. A path
    /// may be a file or a directory, and may no longer exist.
    Changed(Vec<PathBuf>),
    /// Events were lost or can't be trusted: rescan the whole folder.
    Rescan,
    /// The folder root itself was removed or moved away. The watcher is now
    /// useless; create a new one once the root is back.
    RootRemoved,
}

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("folder {path} is not accessible: {source}")]
    Root {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot watch {path}: {source}")]
    Watch {
        path: PathBuf,
        #[source]
        source: notify::Error,
    },
}

/// Watches one folder recursively until dropped.
pub struct FolderWatcher {
    root: PathBuf,
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
}

impl fmt::Debug for FolderWatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FolderWatcher")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl FolderWatcher {
    /// Start watching `root`. `on_event` runs on the watcher's own thread, so
    /// it should only forward the event (for example into a channel).
    pub fn new(
        root: &Path,
        debounce: Duration,
        mut on_event: impl FnMut(WatchEvent) + Send + 'static,
    ) -> Result<Self, WatchError> {
        // Watch the canonical path: macOS reports events under the real path
        // (e.g. /private/var for /var), and stripping the root prefix from
        // event paths only works if both agree.
        let root = std::fs::canonicalize(root).map_err(|source| WatchError::Root {
            path: root.to_path_buf(),
            source,
        })?;

        let handler_root = root.clone();
        let mut debouncer = notify_debouncer_full::new_debouncer(
            debounce,
            None,
            move |result: DebounceEventResult| {
                let reports = match result {
                    Ok(events) => classify(&handler_root, &events, handler_root.exists()),
                    Err(errors) => {
                        for error in errors {
                            tracing::warn!(root = %handler_root.display(), %error, "watcher error");
                        }
                        vec![WatchEvent::Rescan]
                    }
                };
                for report in reports {
                    on_event(report);
                }
            },
        )
        .map_err(|source| WatchError::Watch {
            path: root.clone(),
            source,
        })?;

        debouncer
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|source| WatchError::Watch {
                path: root.clone(),
                source,
            })?;

        Ok(Self {
            root,
            _debouncer: debouncer,
        })
    }

    /// The canonical folder root being watched.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Turn one debounced batch into reports. Pure, so it can be unit-tested;
/// `root_exists` is passed in rather than checked here.
fn classify(root: &Path, events: &[DebouncedEvent], root_exists: bool) -> Vec<WatchEvent> {
    let root_gone = !root_exists
        || events.iter().any(|event| {
            matches!(event.kind, EventKind::Remove(_)) && event.paths.iter().any(|p| p == root)
        });
    if root_gone {
        return vec![WatchEvent::RootRemoved];
    }
    if events.iter().any(|event| event.need_rescan()) {
        return vec![WatchEvent::Rescan];
    }

    let mut changed = BTreeSet::new();
    for event in events {
        if matches!(event.kind, EventKind::Access(_)) {
            continue;
        }
        for path in &event.paths {
            let Ok(relative) = path.strip_prefix(root) else {
                // Outside the root (shouldn't happen with a canonical root).
                tracing::debug!(path = %path.display(), "event outside folder root");
                continue;
            };
            if relative.as_os_str().is_empty() || is_nebula_temp(relative) {
                continue;
            }
            changed.insert(relative.to_path_buf());
        }
    }

    if changed.is_empty() {
        Vec::new()
    } else {
        vec![WatchEvent::Changed(changed.into_iter().collect())]
    }
}

fn is_nebula_temp(relative: &Path) -> bool {
    relative
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(TEMP_PREFIX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::Event;
    use notify::event::{AccessKind, CreateKind, Flag, ModifyKind, RemoveKind};
    use std::time::Instant;

    fn event(kind: EventKind, paths: &[&Path]) -> DebouncedEvent {
        let mut event = Event::new(kind);
        for path in paths {
            event = event.add_path(path.to_path_buf());
        }
        DebouncedEvent::new(event, Instant::now())
    }

    fn root() -> PathBuf {
        PathBuf::from("/sync/root")
    }

    #[test]
    fn reports_relative_paths_sorted_and_deduplicated() {
        let root = root();
        let events = [
            event(EventKind::Create(CreateKind::File), &[&root.join("b.txt")]),
            event(EventKind::Modify(ModifyKind::Any), &[&root.join("a/c.txt")]),
            event(EventKind::Modify(ModifyKind::Any), &[&root.join("b.txt")]),
        ];
        assert_eq!(
            classify(&root, &events, true),
            vec![WatchEvent::Changed(vec![
                PathBuf::from("a/c.txt"),
                PathBuf::from("b.txt")
            ])]
        );
    }

    #[test]
    fn ignores_access_events_and_nebula_temp_files() {
        let root = root();
        let events = [
            event(
                EventKind::Access(AccessKind::Any),
                &[&root.join("read.txt")],
            ),
            event(
                EventKind::Create(CreateKind::File),
                &[&root.join("dir/.nebula-tmp-abc123")],
            ),
        ];
        assert!(classify(&root, &events, true).is_empty());
    }

    #[test]
    fn ignores_paths_outside_the_root_and_the_root_itself() {
        let root = root();
        let events = [
            event(
                EventKind::Modify(ModifyKind::Any),
                &[Path::new("/elsewhere/x")],
            ),
            event(EventKind::Modify(ModifyKind::Any), &[&root]),
        ];
        assert!(classify(&root, &events, true).is_empty());
    }

    #[test]
    fn rescan_flag_requests_a_full_rescan() {
        let root = root();
        let mut flagged = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        flagged = flagged.add_path(root.clone());
        let events = [
            event(EventKind::Create(CreateKind::File), &[&root.join("a")]),
            DebouncedEvent::new(flagged, Instant::now()),
        ];
        assert_eq!(classify(&root, &events, true), vec![WatchEvent::Rescan]);
    }

    #[test]
    fn removing_the_root_is_reported() {
        let root = root();
        let removed = [event(EventKind::Remove(RemoveKind::Folder), &[&root])];
        assert_eq!(
            classify(&root, &removed, true),
            vec![WatchEvent::RootRemoved]
        );
        // Or the root is simply gone when the batch arrives.
        let any = [event(
            EventKind::Modify(ModifyKind::Any),
            &[&root.join("a")],
        )];
        assert_eq!(classify(&root, &any, false), vec![WatchEvent::RootRemoved]);
    }
}
