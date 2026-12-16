//! Sync machinery that touches the filesystem: watching opted-in folders,
//! scanning them into the index and (Phase 3) the sync engine.
//!
//! Only folders the user explicitly added are ever watched or scanned.

pub mod ignore;
pub mod scanner;
pub mod watcher;
