//! What to do when two devices' versions of a file differ (#5).
//!
//! Rules (both peers must reach the same answer, so they are symmetric):
//!
//! 1. Remote version is newer (`Before`) → take it; local is newer (`After`)
//!    → keep it.
//! 2. Same version vector: same content → keep local (nothing to do);
//!    different content → conflict (equal vectors with different bytes means
//!    a device lost history; never silently pick one).
//! 3. Concurrent edits:
//!    - same content on both sides → keep local (no copy needed);
//!    - both deleted → keep local;
//!    - delete vs edit → **the edit wins** (`TakeRemote` / `KeepLocal`), no copy;
//!    - otherwise → `Conflict`: newest `mtime_ns` wins the original path,
//!      ties broken by `modified_by`, then `content_hash` (all larger wins).
//!      The loser is saved under [`conflict_copy_name`].
//!
//! SCAFFOLD (#5): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #5"]` lines in the tests below.
//! Reference: capstone `crates/nebula-core/src/conflict.rs`.

use crate::manifest::FileEntry;
use crate::path::{PathError, RelPath};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    KeepLocal,
    TakeRemote,
    /// Both versions are kept: `winner` keeps the original path, the other is
    /// written to a conflict copy.
    Conflict {
        winner: Side,
    },
}

pub fn resolve(local: &FileEntry, remote: &FileEntry) -> Resolution {
    let _ = (local, remote);
    unimplemented!("#5: resolve")
}

/// Where the losing version goes:
/// `dir/name (conflict from <device_label> <YYYY-MM-DD HHMMSS>).ext`,
/// where the extension is everything after the **last** dot of the file name
/// (a leading dot, as in `.bashrc`, is not an extension) and the time is the
/// loser's `mtime_ns` in UTC. Errors if the result isn't a valid `RelPath`
/// (for example a label containing `/`).
pub fn conflict_copy_name(
    path: &RelPath,
    device_label: &str,
    mtime_ns: i64,
) -> Result<RelPath, PathError> {
    let _ = (path, device_label, mtime_ns);
    unimplemented!("#5: conflict_copy_name")
}

/// `ns` since the Unix epoch as `YYYY-MM-DD HHMMSS` in UTC (no `:`, which
/// Windows forbids in file names). No date crate needed: convert days to a
/// civil date by hand (e.g. Howard Hinnant's `civil_from_days`).
pub fn format_utc(ns: i64) -> String {
    let _ = ns;
    unimplemented!("#5: format_utc")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::VersionVector;
    use crate::{DeviceId, Digest};
    use proptest::prelude::*;

    fn dev(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 32])
    }

    fn file(versions: &[(u8, u64)], content: &[u8], mtime_ns: i64, by: u8) -> FileEntry {
        let mut version = VersionVector::new();
        for &(d, at) in versions {
            version.bump(dev(d), at);
        }
        FileEntry {
            path: RelPath::new("doc.txt").unwrap(),
            size: content.len() as u64,
            mtime_ns,
            content_hash: Digest::of(content),
            chunks: Vec::new(),
            version,
            modified_by: dev(by),
            deleted: false,
        }
    }

    fn deleted(mut entry: FileEntry) -> FileEntry {
        entry.deleted = true;
        entry
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn newer_side_wins_without_conflict() {
        let old = file(&[(1, 10)], b"v1", 10, 1);
        let new = file(&[(1, 10), (2, 20)], b"v2", 20, 2);
        assert_eq!(resolve(&old, &new), Resolution::TakeRemote);
        assert_eq!(resolve(&new, &old), Resolution::KeepLocal);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn equal_versions() {
        let a = file(&[(1, 10)], b"same", 10, 1);
        assert_eq!(resolve(&a, &a.clone()), Resolution::KeepLocal);
        let mut b = a.clone();
        b.content_hash = Digest::of(b"different");
        assert!(matches!(resolve(&a, &b), Resolution::Conflict { .. }));
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn concurrent_identical_content_is_not_a_conflict() {
        let a = file(&[(1, 10)], b"same", 10, 1);
        let b = file(&[(2, 20)], b"same", 20, 2);
        assert_eq!(resolve(&a, &b), Resolution::KeepLocal);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn concurrent_edits_newest_mtime_wins() {
        let older = file(&[(1, 10)], b"mine", 100, 1);
        let newer = file(&[(2, 20)], b"theirs", 200, 2);
        assert_eq!(
            resolve(&older, &newer),
            Resolution::Conflict {
                winner: Side::Remote
            }
        );
        assert_eq!(
            resolve(&newer, &older),
            Resolution::Conflict {
                winner: Side::Local
            }
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn equal_mtimes_break_ties_by_device_then_hash() {
        let low = file(&[(1, 10)], b"a", 100, 1);
        let high = file(&[(2, 20)], b"b", 100, 2);
        assert_eq!(
            resolve(&low, &high),
            Resolution::Conflict {
                winner: Side::Remote
            }
        );
        assert_eq!(
            resolve(&high, &low),
            Resolution::Conflict {
                winner: Side::Local
            }
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn edit_beats_concurrent_delete() {
        let edit = file(&[(1, 10)], b"edited", 100, 1);
        let delete = deleted(file(&[(2, 20)], b"", 999, 2));
        assert_eq!(resolve(&edit, &delete), Resolution::KeepLocal);
        assert_eq!(resolve(&delete, &edit), Resolution::TakeRemote);
        let delete_too = deleted(file(&[(1, 30)], b"", 5, 1));
        assert_eq!(resolve(&delete, &delete_too), Resolution::KeepLocal);
    }

    fn any_entry() -> impl Strategy<Value = FileEntry> {
        (
            prop::collection::vec((1u8..4, 1u64..5), 0..3),
            prop::sample::select(vec![b"x".to_vec(), b"y".to_vec()]),
            0i64..3,
            1u8..4,
            any::<bool>(),
        )
            .prop_map(|(versions, content, mtime, by, is_deleted)| {
                let entry = file(&versions, &content, mtime, by);
                if is_deleted { deleted(entry) } else { entry }
            })
    }

    proptest! {
        /// Both peers must agree which *version* ends up at the original path.
        #[test]
        #[ignore = "scaffold #5"]
        fn resolution_is_symmetric(a in any_entry(), b in any_entry()) {
            let kept_by_a = match resolve(&a, &b) {
                Resolution::KeepLocal | Resolution::Conflict { winner: Side::Local } => &a,
                Resolution::TakeRemote | Resolution::Conflict { winner: Side::Remote } => &b,
            };
            let kept_by_b = match resolve(&b, &a) {
                Resolution::KeepLocal | Resolution::Conflict { winner: Side::Local } => &b,
                Resolution::TakeRemote | Resolution::Conflict { winner: Side::Remote } => &a,
            };
            prop_assert_eq!(
                (kept_by_a.content_hash, kept_by_a.deleted),
                (kept_by_b.content_hash, kept_by_b.deleted)
            );
        }
    }

    const T: i64 = 1_797_342_302_000_000_000; // 2026-12-15 13:45:02 UTC

    #[test]
    #[ignore = "scaffold #5"]
    fn format_utc_examples() {
        assert_eq!(format_utc(0), "1970-01-01 000000");
        assert_eq!(format_utc(T), "2026-12-15 134502");
        assert_eq!(format_utc(951_868_799_000_000_000), "2000-02-29 235959");
        assert_eq!(
            format_utc(T + 999_999_999),
            "2026-12-15 134502",
            "sub-second truncates"
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn conflict_copy_names() {
        let name = |path: &str| {
            conflict_copy_name(&RelPath::new(path).unwrap(), "Lucas MacBook", T)
                .unwrap()
                .to_string()
        };
        assert_eq!(
            name("notes.txt"),
            "notes (conflict from Lucas MacBook 2026-12-15 134502).txt"
        );
        assert_eq!(
            name("a/b/notes.txt"),
            "a/b/notes (conflict from Lucas MacBook 2026-12-15 134502).txt"
        );
        assert_eq!(
            name("Makefile"),
            "Makefile (conflict from Lucas MacBook 2026-12-15 134502)"
        );
        assert_eq!(
            name(".bashrc"),
            ".bashrc (conflict from Lucas MacBook 2026-12-15 134502)"
        );
        assert_eq!(
            name("x.tar.gz"),
            "x.tar (conflict from Lucas MacBook 2026-12-15 134502).gz"
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn conflict_copy_name_rejects_labels_that_make_invalid_paths() {
        let path = RelPath::new("a.txt").unwrap();
        assert!(conflict_copy_name(&path, "evil/../label", T).is_err());
    }
}
