//! Manifest entries (#5): what a device knows about one file in a folder.
//!
//! SCAFFOLD (#5): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #5"]` lines in the tests below.
//! Reference: capstone `crates/nebula-core/src/manifest.rs`.

use serde::{Deserialize, Serialize};

use crate::chunker::Chunk;
use crate::path::RelPath;
use crate::version::VersionVector;
use crate::{DeviceId, Digest};

/// One chunk of a file as recorded in the manifest: enough to request it
/// from a peer and to place it while rebuilding the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkRef {
    pub hash: Digest,
    pub len: u32,
}

impl From<&Chunk> for ChunkRef {
    fn from(chunk: &Chunk) -> Self {
        Self {
            hash: chunk.hash.into(),
            len: chunk.len,
        }
    }
}

/// The state of one file in a synced folder. A deleted file stays in the
/// manifest as a tombstone so the deletion itself can sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: RelPath,
    pub size: u64,
    /// Modification time in ns since the Unix epoch. Only used to skip
    /// re-hashing unchanged files and to break ties between conflicts.
    pub mtime_ns: i64,
    /// BLAKE3 of the whole file.
    pub content_hash: Digest,
    pub chunks: Vec<ChunkRef>,
    pub version: VersionVector,
    /// The device that made the latest change.
    pub modified_by: DeviceId,
    pub deleted: bool,
}

impl FileEntry {
    /// Turn this entry into a tombstone for a deletion by `device` at
    /// `now_ns`: deleted, size 0, empty-content hash, no chunks, version
    /// bumped, `modified_by` updated. `mtime_ns` is kept.
    pub fn mark_deleted(&mut self, device: DeviceId, now_ns: u64) {
        let _ = (device, now_ns);
        unimplemented!("#5: FileEntry::mark_deleted")
    }
}

/// Chunks in `want` whose hash is not in `have`, each listed once, in
/// first-seen order. Exactly what has to cross the network to rebuild `want`.
pub fn missing_chunks<'a>(have: &[ChunkRef], want: &'a [ChunkRef]) -> Vec<&'a ChunkRef> {
    let _ = (have, want);
    unimplemented!("#5: missing_chunks")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(n: u8) -> ChunkRef {
        ChunkRef {
            hash: Digest::of(&[n]),
            len: 1,
        }
    }

    fn entry() -> FileEntry {
        let mut version = VersionVector::new();
        version.bump(DeviceId::from_bytes([1; 32]), 10);
        FileEntry {
            path: RelPath::new("a.txt").unwrap(),
            size: 2,
            mtime_ns: 42,
            content_hash: Digest::of(b"ab"),
            chunks: vec![chunk(1), chunk(2)],
            version,
            modified_by: DeviceId::from_bytes([1; 32]),
            deleted: false,
        }
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn mark_deleted_makes_a_newer_tombstone() {
        let before = entry();
        let mut after = before.clone();
        let deleter = DeviceId::from_bytes([2; 32]);
        after.mark_deleted(deleter, 20);

        assert!(after.deleted);
        assert_eq!(after.size, 0);
        assert!(after.chunks.is_empty());
        assert_eq!(after.content_hash, Digest::of(&[]));
        assert_eq!(after.modified_by, deleter);
        assert_eq!(after.mtime_ns, before.mtime_ns);
        assert_eq!(
            after.version.compare(&before.version),
            crate::version::Causality::After
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn missing_chunks_skips_ones_we_have_and_duplicates() {
        let have = [chunk(1), chunk(2)];
        let want = [chunk(3), chunk(1), chunk(4), chunk(3), chunk(2)];
        let missing: Vec<ChunkRef> = missing_chunks(&have, &want).into_iter().copied().collect();
        assert_eq!(missing, [chunk(3), chunk(4)]);
        assert!(missing_chunks(&want, &have).is_empty());
        assert_eq!(missing_chunks(&[], &[chunk(5)]).len(), 1);
    }

    #[test]
    #[ignore = "scaffold #4"] // needs RelPath
    fn file_entry_serde_round_trip() {
        let original = entry();
        let bytes = postcard::to_stdvec(&original).unwrap();
        assert_eq!(postcard::from_bytes::<FileEntry>(&bytes).unwrap(), original);
    }
}
