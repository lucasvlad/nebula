//! Pure building blocks of the Nebula sync engine.
//!
//! This crate does no filesystem or network IO, so everything in it can be
//! unit- and property-tested in isolation. Phase 1 fills it in (see
//! `docs/ROADMAP.md`): `RelPath`, `VersionVector`, the content-defined
//! chunker, file manifests and conflict resolution.

/// Wire/protocol generation implemented by this build. Bumped whenever peers
/// built from different versions could no longer understand each other.
pub const PROTOCOL_VERSION: u32 = 0;

pub mod chunker;
pub mod conflict;
mod id;
pub mod manifest;
pub mod path;
pub mod version;

pub use id::{DeviceId, Digest, FolderId};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_version_is_pre_release() {
        assert_eq!(PROTOCOL_VERSION, 0);
    }
}
