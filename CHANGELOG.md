# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Project foundation: Cargo workspace, CI on macOS/Windows/Linux, cargo-deny policy,
  roadmap and architecture decision records, placeholder GPUI window.
- App shell: sidebar navigation (Folders, Devices, Activity, Settings), empty states,
  and a light / dark / follow-system appearance setting.
- `nebula-sync` crate with a debounced folder watcher that ignores Nebula's own temp files.
- Licensing: PolyForm Noncommercial 1.0.0 with commercial licenses for business use,
  contributor license agreement and CONTRIBUTING guide.
- Content-defined chunker in `nebula-core` (FastCDC 2020, 4/16/64 KiB, BLAKE3 chunk IDs) with a
  streaming reader and a benchmark against the capstone chunker (ADR 0006).
