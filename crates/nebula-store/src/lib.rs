//! Nebula's local index (#7): one SQLite database per device (WAL mode),
//! holding the folders the user opted into, every file's manifest entry, and
//! settings. Crash-safe: every multi-row change is one transaction.
//!
//! Schema v1 (adjust freely, it's yours; keep `SCHEMA_VERSION` in step):
//!
//! - `folders(id BLOB PRIMARY KEY /* FolderId, 16 bytes */, label TEXT UNIQUE,
//!   root TEXT UNIQUE, mode INTEGER, added_at_ns INTEGER, last_scan_ns INTEGER NULL)`
//! - `files(folder BLOB REFERENCES folders ON DELETE CASCADE, path TEXT,
//!   sequence INTEGER, entry BLOB /* postcard FileEntry */, PRIMARY KEY (folder, path))`
//!   plus an index on `(folder, sequence)` for `files_since`
//! - `devices(id BLOB PRIMARY KEY, name TEXT, last_seen_ns INTEGER NULL)`:
//!   created now, used from Phase 2
//! - `settings(key TEXT PRIMARY KEY, value TEXT)`
//!
//! Migrations: `PRAGMA user_version` holds the schema version. `open` runs
//! every migration newer than the file's version, in order, and refuses a
//! database newer than this build understands. Also set `journal_mode=WAL`,
//! `foreign_keys=ON` and a busy timeout.
//!
//! Opt-in invariant: only folders the user explicitly added (or, from
//! Phase 3, accepted) are ever stored.
//!
//! SCAFFOLD (#7): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #7"]` lines in the tests below. The tests also need
//! `RelPath` (#4), so do #4 first. Reference: capstone
//! `crates/nebula-sync/src/store.rs`.

use std::path::{Path, PathBuf};

use nebula_core::FolderId;
use nebula_core::manifest::FileEntry;
use nebula_core::path::RelPath;

/// Schema version this build creates and understands.
pub const SCHEMA_VERSION: u32 = 1;

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("could not encode or decode a stored entry: {0}")]
    Encoding(#[from] postcard::Error),
    #[error(
        "database schema v{found} is newer than this version of Nebula supports (v{supported})"
    )]
    SchemaTooNew { found: u32, supported: u32 },
    #[error("{0} is already a Nebula folder")]
    DuplicateRoot(PathBuf),
    #[error("a folder named {0:?} already exists")]
    DuplicateLabel(String),
    #[error("unknown folder {0}")]
    UnknownFolder(FolderId),
    #[error("could not generate a folder ID: {0}")]
    Random(getrandom::Error),
}

/// What this device does with a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMode {
    /// Known, nothing synced (default for folders offered by other devices).
    Off,
    /// Full two-way copy on this device.
    Mirror,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub label: String,
    /// Absolute path of the folder on this device.
    pub root: PathBuf,
    pub mode: FolderMode,
    pub added_at_ns: i64,
    pub last_scan_ns: Option<i64>,
}

/// A file entry plus the local sequence number of its latest change. Peers
/// remember the highest sequence they've seen and later ask only for newer
/// ones (delta index exchange, as in Syncthing's BEP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedFile {
    pub sequence: u64,
    pub entry: FileEntry,
}

#[derive(Debug)]
pub struct Store {
    #[allow(dead_code)] // used once #7 is implemented
    conn: rusqlite::Connection,
}

impl Store {
    /// Open (creating if needed) and migrate the database at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        let _ = path;
        unimplemented!("#7: Store::open")
    }

    /// A fresh in-memory database, for tests.
    pub fn open_in_memory() -> Result<Self> {
        unimplemented!("#7: Store::open_in_memory")
    }

    pub fn schema_version(&self) -> Result<u32> {
        unimplemented!("#7: Store::schema_version")
    }

    /// Add a folder with a new random `FolderId` (16 bytes from `getrandom`).
    pub fn add_folder(
        &mut self,
        root: &Path,
        label: &str,
        mode: FolderMode,
        now_ns: i64,
    ) -> Result<Folder> {
        let _ = (root, label, mode, now_ns);
        unimplemented!("#7: Store::add_folder")
    }

    pub fn folder(&self, id: FolderId) -> Result<Option<Folder>> {
        let _ = id;
        unimplemented!("#7: Store::folder")
    }

    /// All folders, ordered by label.
    pub fn folders(&self) -> Result<Vec<Folder>> {
        unimplemented!("#7: Store::folders")
    }

    /// Forget a folder and its index. Never touches the files on disk.
    /// Returns false if there was no such folder.
    pub fn remove_folder(&mut self, id: FolderId) -> Result<bool> {
        let _ = id;
        unimplemented!("#7: Store::remove_folder")
    }

    pub fn set_folder_mode(&mut self, id: FolderId, mode: FolderMode) -> Result<()> {
        let _ = (id, mode);
        unimplemented!("#7: Store::set_folder_mode")
    }

    /// Every entry of a folder (tombstones included), ordered by path.
    pub fn files(&self, folder: FolderId) -> Result<Vec<FileEntry>> {
        let _ = folder;
        unimplemented!("#7: Store::files")
    }

    pub fn file(&self, folder: FolderId, path: &RelPath) -> Result<Option<FileEntry>> {
        let _ = (folder, path);
        unimplemented!("#7: Store::file")
    }

    /// Record the result of a scan in **one transaction**: upsert each
    /// changed entry with the folder's next sequence number (1, 2, 3, …;
    /// independent per folder) and set `last_scan_ns`. Returns the folder's
    /// highest sequence afterwards (unchanged if `changed` is empty).
    pub fn apply_scan(
        &mut self,
        folder: FolderId,
        changed: &[FileEntry],
        scanned_at_ns: i64,
    ) -> Result<u64> {
        let _ = (folder, changed, scanned_at_ns);
        unimplemented!("#7: Store::apply_scan")
    }

    /// Entries changed after `after_sequence`, ordered by sequence.
    pub fn files_since(&self, folder: FolderId, after_sequence: u64) -> Result<Vec<IndexedFile>> {
        let _ = (folder, after_sequence);
        unimplemented!("#7: Store::files_since")
    }

    /// Highest sequence in the folder, 0 if none.
    pub fn max_sequence(&self, folder: FolderId) -> Result<u64> {
        let _ = folder;
        unimplemented!("#7: Store::max_sequence")
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let _ = key;
        unimplemented!("#7: Store::setting")
    }

    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        let _ = (key, value);
        unimplemented!("#7: Store::set_setting")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nebula_core::version::VersionVector;
    use nebula_core::{DeviceId, Digest};

    fn entry(path: &str, content: &[u8], deleted: bool) -> FileEntry {
        let device = DeviceId::from_bytes([1; 32]);
        let mut version = VersionVector::new();
        version.bump(device, 1);
        FileEntry {
            path: RelPath::new(path).unwrap(),
            size: content.len() as u64,
            mtime_ns: 1,
            content_hash: Digest::of(content),
            chunks: Vec::new(),
            version,
            modified_by: device,
            deleted,
        }
    }

    fn mirror(store: &mut Store, root: &str, label: &str) -> Folder {
        store
            .add_folder(Path::new(root), label, FolderMode::Mirror, 100)
            .unwrap()
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn new_database_is_migrated_and_uses_wal() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.db");
        let store = Store::open(&db).unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        drop(store);

        let raw = rusqlite::Connection::open(&db).unwrap();
        let mode: String = raw
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.db");
        rusqlite::Connection::open(&db)
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        match Store::open(&db) {
            Err(StoreError::SchemaTooNew { found, supported }) => {
                assert_eq!((found, supported), (999, SCHEMA_VERSION));
            }
            other => panic!("expected SchemaTooNew, got {other:?}"),
        }
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn data_survives_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.db");
        let folder = {
            let mut store = Store::open(&db).unwrap();
            let folder = mirror(&mut store, "/home/me/Docs", "Docs");
            store
                .apply_scan(folder.id, &[entry("a.txt", b"a", false)], 200)
                .unwrap();
            store.set_setting("device_name", "MacBook").unwrap();
            folder
        };
        let store = Store::open(&db).unwrap();
        assert_eq!(store.folders().unwrap().len(), 1);
        assert_eq!(store.files(folder.id).unwrap().len(), 1);
        assert_eq!(
            store.setting("device_name").unwrap().as_deref(),
            Some("MacBook")
        );
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn add_list_and_remove_folders() {
        let mut store = Store::open_in_memory().unwrap();
        assert!(
            store.folders().unwrap().is_empty(),
            "nothing is synced by default"
        );

        let docs = mirror(&mut store, "/home/me/Docs", "Docs");
        let art = mirror(&mut store, "/home/me/Art", "Art");
        assert_ne!(docs.id, art.id, "folder IDs are random");
        assert_eq!(docs.mode, FolderMode::Mirror);
        assert_eq!(docs.added_at_ns, 100);
        assert_eq!(docs.last_scan_ns, None);

        let labels: Vec<String> = store
            .folders()
            .unwrap()
            .into_iter()
            .map(|f| f.label)
            .collect();
        assert_eq!(labels, ["Art", "Docs"]);
        assert_eq!(store.folder(docs.id).unwrap(), Some(docs.clone()));

        assert!(store.remove_folder(docs.id).unwrap());
        assert!(!store.remove_folder(docs.id).unwrap());
        assert_eq!(store.folder(docs.id).unwrap(), None);
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn duplicate_roots_and_labels_are_rejected() {
        let mut store = Store::open_in_memory().unwrap();
        mirror(&mut store, "/a", "A");
        assert!(matches!(
            store.add_folder(Path::new("/a"), "Other", FolderMode::Mirror, 1),
            Err(StoreError::DuplicateRoot(_))
        ));
        assert!(matches!(
            store.add_folder(Path::new("/b"), "A", FolderMode::Mirror, 1),
            Err(StoreError::DuplicateLabel(_))
        ));
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn folder_mode_can_change() {
        let mut store = Store::open_in_memory().unwrap();
        let folder = mirror(&mut store, "/a", "A");
        store.set_folder_mode(folder.id, FolderMode::Off).unwrap();
        assert_eq!(
            store.folder(folder.id).unwrap().unwrap().mode,
            FolderMode::Off
        );
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn apply_scan_assigns_increasing_sequences_per_folder() {
        let mut store = Store::open_in_memory().unwrap();
        let a = mirror(&mut store, "/a", "A");
        let b = mirror(&mut store, "/b", "B");

        let max = store
            .apply_scan(
                a.id,
                &[entry("x", b"1", false), entry("y", b"1", false)],
                200,
            )
            .unwrap();
        assert_eq!(max, 2);
        assert_eq!(store.folder(a.id).unwrap().unwrap().last_scan_ns, Some(200));

        // Only `x` changes: it gets sequence 3, `y` keeps 2.
        assert_eq!(
            store
                .apply_scan(a.id, &[entry("x", b"2", false)], 300)
                .unwrap(),
            3
        );
        let since: Vec<(u64, String)> = store
            .files_since(a.id, 2)
            .unwrap()
            .into_iter()
            .map(|f| (f.sequence, f.entry.path.to_string()))
            .collect();
        assert_eq!(since, [(3, "x".to_owned())]);
        assert_eq!(store.files_since(a.id, 0).unwrap().len(), 2);
        assert_eq!(
            store
                .file(a.id, &RelPath::new("x").unwrap())
                .unwrap()
                .unwrap()
                .content_hash,
            Digest::of(b"2")
        );

        // A scan with no changes keeps the sequence but records the time.
        assert_eq!(store.apply_scan(a.id, &[], 400).unwrap(), 3);
        assert_eq!(store.folder(a.id).unwrap().unwrap().last_scan_ns, Some(400));

        // Sequences are per folder.
        assert_eq!(store.max_sequence(b.id).unwrap(), 0);
        assert_eq!(
            store
                .apply_scan(b.id, &[entry("z", b"1", false)], 500)
                .unwrap(),
            1
        );
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn tombstones_are_kept_and_files_are_ordered_by_path() {
        let mut store = Store::open_in_memory().unwrap();
        let folder = mirror(&mut store, "/a", "A");
        store
            .apply_scan(
                folder.id,
                &[
                    entry("b", b"1", false),
                    entry("a", b"", true),
                    entry("c/d", b"1", false),
                ],
                1,
            )
            .unwrap();
        let files = store.files(folder.id).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a", "b", "c/d"]);
        assert!(files[0].deleted);
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn removing_a_folder_drops_its_index() {
        let mut store = Store::open_in_memory().unwrap();
        let folder = mirror(&mut store, "/a", "A");
        store
            .apply_scan(folder.id, &[entry("x", b"1", false)], 1)
            .unwrap();
        store.remove_folder(folder.id).unwrap();
        // Re-adding the same root gets a new ID and an empty index.
        let again = mirror(&mut store, "/a", "A");
        assert_ne!(again.id, folder.id);
        assert!(store.files(again.id).unwrap().is_empty());
    }

    #[test]
    #[ignore = "scaffold #7"]
    fn settings_round_trip_and_overwrite() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("theme").unwrap(), None);
        store.set_setting("theme", "dark").unwrap();
        store.set_setting("theme", "light").unwrap();
        assert_eq!(store.setting("theme").unwrap().as_deref(), Some("light"));
    }
}
