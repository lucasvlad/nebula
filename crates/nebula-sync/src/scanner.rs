//! Folder scanner (#8): walks one opted-in folder and brings its index up to
//! date. New and changed files are chunked and get a version bump; files
//! that vanished become tombstones.
//!
//! Rules:
//!
//! - Walk the folder root only. Never follow symlinks (skip them with
//!   `SkipReason::Symlink`), never leave the root.
//! - Skip ignored paths (`IgnoreRules::load(root)`) without reporting them,
//!   and Nebula's own `.nebula-tmp-*` files (`watcher::TEMP_PREFIX`).
//! - Turn each name into a `RelPath`; invalid ones are skipped with a reason.
//!   Paths that collide by letter case (`case_collisions`) are all skipped.
//! - Change detection: if size and mtime match the index, trust it **unless**
//!   the mtime is within `RACY_WINDOW_NS` of the folder's previous scan
//!   (coarse mtime filesystems): then re-hash. Otherwise read the file once
//!   through `ChunkReader`, which gives chunks and the whole-file hash.
//!   Content equal to the index → unchanged (just refresh size/mtime).
//! - New or changed file → `version.bump(device, now_ns)`, `modified_by = device`.
//! - **Tombstones only when certain:** an indexed file that is not on disk
//!   becomes deleted (`mark_deleted`) only if its parent directory was read
//!   successfully and it wasn't skipped. A missing root is an error, and
//!   nothing is ever deleted because of it.
//! - A file that changes while it is being read is skipped (`Changing`) and
//!   picked up by the next scan.
//! - All changes are written with one `store.apply_scan(...)` call.
//!
//! SCAFFOLD (#8): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #8"]` lines in `tests/scanner.rs`.
//! Reference: capstone `crates/nebula-sync/src/scanner.rs`.

use std::io;
use std::path::PathBuf;

use nebula_core::DeviceId;
use nebula_core::path::{PathError, RelPath};
use nebula_store::{Folder, Store, StoreError};

/// A file whose mtime is this close to (or after) the previous scan is
/// re-hashed even when size and mtime look unchanged: some filesystems store
/// mtime with 2-second precision, so an edit right after a scan can keep the
/// same mtime (the "racy git" problem).
pub const RACY_WINDOW_NS: i64 = 2_000_000_000;

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("folder {0} is missing or not a directory")]
    RootMissing(PathBuf),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// What a scan found. Paths in each list are sorted.
#[derive(Debug, Default)]
pub struct ScanReport {
    pub added: Vec<RelPath>,
    pub modified: Vec<RelPath>,
    pub deleted: Vec<RelPath>,
    /// Files whose content is the same as in the index.
    pub unchanged: usize,
    pub skipped: Vec<Skipped>,
    /// Bytes read and chunked during this scan.
    pub read_bytes: u64,
}

impl ScanReport {
    pub fn has_changes(&self) -> bool {
        !(self.added.is_empty() && self.modified.is_empty() && self.deleted.is_empty())
    }
}

/// A path the scanner left alone, and why (shown to the user).
#[derive(Debug)]
pub struct Skipped {
    /// Relative to the folder root. A `PathBuf` because the name may not be a
    /// valid `RelPath` (that can be the reason it was skipped).
    pub path: PathBuf,
    pub reason: SkipReason,
}

#[derive(Debug, thiserror::Error)]
pub enum SkipReason {
    #[error("name is not valid UTF-8")]
    NotUtf8,
    #[error("{0}")]
    InvalidName(PathError),
    #[error("differs only in letter case from another path")]
    CaseCollision,
    #[error("symbolic links are not synced")]
    Symlink,
    #[error("changed while being read; will retry next scan")]
    Changing,
    #[error("could not read: {0}")]
    Unreadable(io::Error),
}

/// Scan `folder` on disk and record changes made by `device` at `now_ns`.
pub fn scan(
    store: &mut Store,
    folder: &Folder,
    device: DeviceId,
    now_ns: i64,
) -> Result<ScanReport, ScanError> {
    let _ = (store, folder, device, now_ns);
    unimplemented!("#8: scan")
}
