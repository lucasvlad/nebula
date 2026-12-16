//! Real-filesystem tests for the scanner (#8).
//!
//! SCAFFOLD (#8): remove the `#[ignore = "scaffold #8"]` lines once `scan`
//! is implemented. Needs #4, #5 and #7 first.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test file: failing loudly is the point

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use nebula_core::path::RelPath;
use nebula_core::version::Causality;
use nebula_core::{DeviceId, Digest};
use nebula_store::{Folder, FolderMode, Store};
use nebula_sync::scanner::{ScanError, ScanReport, SkipReason, scan};

const ME: DeviceId = DeviceId::from_bytes([7; 32]);

struct Fixture {
    dir: tempfile::TempDir,
    store: Store,
    folder: Folder,
    clock: i64,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let folder = store
            .add_folder(dir.path(), "Test", FolderMode::Mirror, 0)
            .unwrap();
        Self {
            dir,
            store,
            folder,
            clock: now_ns(),
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, path: &str, content: &[u8]) {
        let full = self.root().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }

    /// Scan "later": advance our fake clock well past the racy window so
    /// unchanged files are trusted from size + mtime.
    fn scan(&mut self) -> ScanReport {
        self.clock += 10_000_000_000;
        let folder = self.store.folder(self.folder.id).unwrap().unwrap();
        scan(&mut self.store, &folder, ME, self.clock).unwrap()
    }

    fn entry(&self, path: &str) -> nebula_core::manifest::FileEntry {
        self.store
            .file(self.folder.id, &RelPath::new(path).unwrap())
            .unwrap()
            .unwrap_or_else(|| panic!("{path} not indexed"))
    }

    fn indexed(&self) -> Vec<String> {
        self.store
            .files(self.folder.id)
            .unwrap()
            .into_iter()
            .filter(|f| !f.deleted)
            .map(|f| f.path.to_string())
            .collect()
    }
}

fn now_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as i64
}

fn names(paths: &[RelPath]) -> Vec<&str> {
    paths.iter().map(RelPath::as_str).collect()
}

#[test]
#[ignore = "scaffold #8"]
fn first_scan_indexes_every_file_with_hashes_and_chunks() {
    let mut fx = Fixture::new();
    fx.write("a.txt", b"hello");
    fx.write("sub/dir/b.bin", &vec![42u8; 200_000]);
    fx.write("empty", b"");

    let report = fx.scan();
    assert_eq!(names(&report.added), ["a.txt", "empty", "sub/dir/b.bin"]);
    assert!(report.has_changes());
    assert_eq!(report.read_bytes, 200_005);

    let a = fx.entry("a.txt");
    assert_eq!(a.size, 5);
    assert_eq!(a.content_hash, Digest::of(b"hello"));
    assert_eq!(a.chunks.len(), 1);
    assert_eq!(a.modified_by, ME);
    assert!(!a.version.is_empty());
    let b = fx.entry("sub/dir/b.bin");
    assert!(b.chunks.len() > 1, "200 KB splits into several chunks");
    assert_eq!(
        b.chunks.iter().map(|c| u64::from(c.len)).sum::<u64>(),
        200_000
    );
    assert!(fx.entry("empty").chunks.is_empty());
}

#[test]
#[ignore = "scaffold #8"]
fn rescanning_an_unchanged_folder_writes_nothing() {
    let mut fx = Fixture::new();
    fx.write("a.txt", b"hello");
    fx.scan();
    let sequence = fx.store.max_sequence(fx.folder.id).unwrap();

    let report = fx.scan();
    assert!(!report.has_changes());
    assert_eq!(report.unchanged, 1);
    assert_eq!(report.read_bytes, 0, "trusted from size + mtime");
    assert_eq!(fx.store.max_sequence(fx.folder.id).unwrap(), sequence);
}

#[test]
#[ignore = "scaffold #8"]
fn modified_file_gets_a_newer_version() {
    let mut fx = Fixture::new();
    fx.write("a.txt", b"one");
    fx.scan();
    let before = fx.entry("a.txt");

    fx.write("a.txt", b"two, longer");
    let report = fx.scan();
    assert_eq!(names(&report.modified), ["a.txt"]);
    let after = fx.entry("a.txt");
    assert_eq!(after.content_hash, Digest::of(b"two, longer"));
    assert_eq!(after.version.compare(&before.version), Causality::After);
}

#[test]
#[ignore = "scaffold #8"]
fn racy_edit_with_same_size_and_mtime_is_still_detected() {
    let mut fx = Fixture::new();
    fx.write("a.txt", b"aaaa");
    let path = fx.root().join("a.txt");
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    // Scan right as the file was written: its mtime is inside the racy window.
    fx.clock = now_ns() - 10_000_000_000;
    fx.scan();

    // Same size, mtime forced back to the original value.
    fs::write(&path, b"bbbb").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    let folder = fx.store.folder(fx.folder.id).unwrap().unwrap();
    let report = scan(&mut fx.store, &folder, ME, fx.clock + 1).unwrap();
    assert_eq!(names(&report.modified), ["a.txt"]);
}

#[test]
#[ignore = "scaffold #8"]
fn deleted_files_and_directories_become_tombstones() {
    let mut fx = Fixture::new();
    fx.write("keep.txt", b"k");
    fx.write("gone.txt", b"g");
    fx.write("dir/x", b"x");
    fx.write("dir/y", b"y");
    fx.scan();

    fs::remove_file(fx.root().join("gone.txt")).unwrap();
    fs::remove_dir_all(fx.root().join("dir")).unwrap();
    let report = fx.scan();
    assert_eq!(names(&report.deleted), ["dir/x", "dir/y", "gone.txt"]);
    assert!(fx.entry("gone.txt").deleted, "tombstone kept in the index");
    assert_eq!(fx.indexed(), ["keep.txt"]);
}

#[test]
#[ignore = "scaffold #8"]
fn rename_is_a_delete_plus_an_add() {
    let mut fx = Fixture::new();
    fx.write("old.txt", b"content");
    fx.scan();
    fs::rename(fx.root().join("old.txt"), fx.root().join("new.txt")).unwrap();
    let report = fx.scan();
    assert_eq!(names(&report.added), ["new.txt"]);
    assert_eq!(names(&report.deleted), ["old.txt"]);
}

#[test]
#[ignore = "scaffold #8"]
fn case_only_rename_is_handled() {
    let mut fx = Fixture::new();
    fx.write("readme.md", b"r");
    fx.scan();
    // Two-step rename so it works on case-insensitive filesystems too.
    fs::rename(fx.root().join("readme.md"), fx.root().join("tmp-name")).unwrap();
    fs::rename(fx.root().join("tmp-name"), fx.root().join("README.md")).unwrap();
    let report = fx.scan();
    assert_eq!(names(&report.added), ["README.md"]);
    assert_eq!(names(&report.deleted), ["readme.md"]);
    assert_eq!(fx.indexed(), ["README.md"]);
}

#[test]
#[ignore = "scaffold #8"]
fn ignored_and_temp_files_are_not_indexed() {
    let mut fx = Fixture::new();
    fx.write(".nebulaignore", b"*.log\nbuild/\n");
    fx.write("app.log", b"noise");
    fx.write("build/out.bin", b"noise");
    fx.write(".DS_Store", b"noise");
    fx.write(".nebula-tmp-0001", b"partial download");
    fx.write("main.rs", b"fn main() {}");

    let report = fx.scan();
    assert_eq!(fx.indexed(), [".nebulaignore", "main.rs"]);
    assert!(report.skipped.is_empty(), "ignored files are not 'skipped'");
}

#[test]
#[ignore = "scaffold #8"]
fn files_colliding_by_case_are_skipped() {
    let mut fx = Fixture::new();
    fx.write("Notes.txt", b"1");
    if fx.root().join("notes.txt").exists() {
        return; // case-insensitive filesystem: can't create the collision
    }
    fx.write("notes.txt", b"2");
    let report = fx.scan();
    assert!(fx.indexed().is_empty());
    assert_eq!(report.skipped.len(), 2);
    assert!(
        report
            .skipped
            .iter()
            .all(|s| matches!(s.reason, SkipReason::CaseCollision))
    );
}

#[test]
#[ignore = "scaffold #8"]
fn nfd_names_are_indexed_as_nfc() {
    let mut fx = Fixture::new();
    fx.write("cafe\u{301}.txt", b"coffee");
    fx.scan();
    assert_eq!(fx.indexed(), ["caf\u{e9}.txt"]);
}

#[test]
#[ignore = "scaffold #8"]
fn missing_root_is_an_error_and_deletes_nothing() {
    let mut fx = Fixture::new();
    fx.write("a.txt", b"a");
    fx.scan();
    let folder = fx.store.folder(fx.folder.id).unwrap().unwrap();
    let moved: PathBuf = fx.root().with_extension("moved");
    fs::rename(fx.root(), &moved).unwrap();

    let result = scan(&mut fx.store, &folder, ME, fx.clock + 10_000_000_000);
    assert!(matches!(result, Err(ScanError::RootMissing(_))));
    assert_eq!(fx.indexed(), ["a.txt"]);
    fs::rename(&moved, fx.root()).unwrap(); // so TempDir can clean up
}

#[cfg(unix)]
#[test]
#[ignore = "scaffold #8"]
fn symlinks_are_skipped() {
    let mut fx = Fixture::new();
    fx.write("real.txt", b"r");
    std::os::unix::fs::symlink(fx.root().join("real.txt"), fx.root().join("link.txt")).unwrap();
    let report = fx.scan();
    assert_eq!(fx.indexed(), ["real.txt"]);
    assert!(matches!(report.skipped[..], [ref s] if matches!(s.reason, SkipReason::Symlink)));
}

#[cfg(unix)]
#[test]
#[ignore = "scaffold #8"]
fn unreadable_directory_is_skipped_not_deleted() {
    use std::os::unix::fs::PermissionsExt;
    let mut fx = Fixture::new();
    fx.write("locked/a.txt", b"a");
    fx.scan();
    let locked = fx.root().join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let report = fx.scan();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        report.deleted.is_empty(),
        "never delete what we couldn't see"
    );
    assert_eq!(fx.indexed(), ["locked/a.txt"]);
    assert!(
        report
            .skipped
            .iter()
            .any(|s| matches!(s.reason, SkipReason::Unreadable(_)))
    );
}
