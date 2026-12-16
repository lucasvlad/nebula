//! Real-filesystem tests for `FolderWatcher` (FSEvents, inotify or
//! ReadDirectoryChangesW depending on the OS).

#![allow(clippy::unwrap_used, clippy::expect_used)] // test file: failing loudly is the point

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use nebula_sync::watcher::{FolderWatcher, WatchEvent};

const DEBOUNCE: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(10);

fn start(root: &Path) -> (FolderWatcher, Receiver<WatchEvent>) {
    let (tx, rx) = channel();
    let watcher = FolderWatcher::new(root, DEBOUNCE, move |event| {
        let _ = tx.send(event);
    })
    .expect("watch temp dir");
    // Give the OS watcher a moment to arm (FSEvents in particular).
    std::thread::sleep(Duration::from_millis(300));
    (watcher, rx)
}

/// Collect every path reported until `done` is satisfied or we give up.
fn wait_for(rx: &Receiver<WatchEvent>, done: impl Fn(&[PathBuf]) -> bool) -> Vec<PathBuf> {
    let deadline = Instant::now() + PATIENCE;
    let mut seen = Vec::new();
    while !done(&seen) {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(WatchEvent::Changed(paths)) => seen.extend(paths),
            Ok(other) => panic!("unexpected {other:?}"),
            Err(RecvTimeoutError::Timeout) => panic!("timed out; saw {seen:?}"),
            Err(RecvTimeoutError::Disconnected) => panic!("watcher stopped"),
        }
    }
    seen
}

#[test]
fn reports_create_modify_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let (_watcher, rx) = start(dir.path());
    let file = dir.path().join("notes.txt");
    let notes = Path::new("notes.txt");

    fs::write(&file, b"hello").unwrap();
    wait_for(&rx, |seen| seen.iter().any(|p| p == notes));

    fs::write(&file, b"hello again").unwrap();
    wait_for(&rx, |seen| seen.iter().any(|p| p == notes));

    fs::remove_file(&file).unwrap();
    wait_for(&rx, |seen| seen.iter().any(|p| p == notes));
}

#[test]
fn reports_nested_paths_relative_to_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let (_watcher, rx) = start(dir.path());

    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    fs::write(dir.path().join("a/b/deep.txt"), b"x").unwrap();
    let deep = Path::new("a").join("b").join("deep.txt");
    wait_for(&rx, |seen| seen.contains(&deep));
}

#[test]
fn never_reports_nebula_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let (_watcher, rx) = start(dir.path());

    fs::write(dir.path().join(".nebula-tmp-0001"), b"partial download").unwrap();
    // A real change afterwards proves the watcher is alive; by then the temp
    // file's events have been delivered too, and must not include it.
    fs::write(dir.path().join("real.txt"), b"x").unwrap();
    let seen = wait_for(&rx, |seen| seen.iter().any(|p| p == Path::new("real.txt")));
    assert!(
        !seen
            .iter()
            .any(|p| p.to_string_lossy().contains(".nebula-tmp-")),
        "temp file reported: {seen:?}"
    );
}

#[test]
fn missing_root_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope");
    assert!(FolderWatcher::new(&missing, DEBOUNCE, |_| {}).is_err());
}
