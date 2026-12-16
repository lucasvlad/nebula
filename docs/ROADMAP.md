# Nebula roadmap

Living document. Change it in the same PR as the work that changes the plan.
Last revised: 2026-12-15.

## Vision

Nebula links all your computers into one private network of devices, like a
tailnet but for files. It has no cloud, no account and no subscription for
personal use.

- **Opt-in, always.** Nothing is shared or synced by default:
  - A folder exists in Nebula only after you add it on a device.
  - Each other device must accept it before anything downloads.
  - Nothing outside opted-in folders is ever scanned, indexed or visible to peers.
- **Sync what you choose.** A folder you add stays identical on every device
  that mirrors it, with edits flowing in all directions.
- **See everything, store only what you need** (v0.3). Every device's shared
  folders (only those you opted in) show up in Finder / File Explorer as placeholders. Bytes are fetched
  only when a file is opened, and frequently used files stay cached.
- **Works anywhere.** It syncs over the LAN first, across the internet via hole
  punching (relay as fallback), and later over local radio links such as
  Bluetooth.
- **Feels native.** The app is fast and small, with a tray icon, right-click
  "Add to Nebula", and status badges in the file manager.

The capstone (`lucasvlad/nebula-capstone`) proved the sync engine on a LAN. Some
of its code is ported here (see [Reuse from the capstone](#reuse-from-the-capstone)),
but the product is designed fresh.

## Core concepts

| Concept | Meaning |
|---|---|
| **Device** | One installation. Its identity is an Ed25519 key pair, which is also its iroh `EndpointId`. Keys never leave the device. |
| **Network** | The set of devices you trust, similar to a tailnet. You pair a new device with *any* member, and membership then spreads to every member as signed records. Unpairing revokes trust everywhere. |
| **Shared folder** | A folder that a device explicitly publishes to the network (opt-in; never automatic). It has a stable folder ID; the label and local path can differ per device. |
| **Mode** (per device, per folder) | **Off** (default for a folder offered by another device): visible in the app only, nothing downloaded. **Mirror**: a full two-way copy kept in sync (MVP). **On-demand**: placeholders, fetched when opened (v0.3). |
| **Index** | Per-folder metadata: path, size, chunk hashes, version vector, tombstones. Every device holds the index for every folder it can see, even when it has none of the bytes. This is what makes on-demand mode possible later. |

## Architecture

```text
                 ┌──────────────────────────────────────────────┐
  nebula-app     │  GPUI + GPUI Kit UI · tray · autostart       │  (v0.3+: separate
  (binary)       └───────────────┬──────────────────────────────┘   daemon over IPC)
                                 │ commands ↓   ↑ events
                 ┌───────────────▼──────────────────────────────┐
  nebula-node    │  Node facade: runtime, sessions, wiring       │
                 └──┬──────────────┬─────────────────┬──────────┘
  nebula-sync    scanner · watcher · engine (pure state machine) · apply
  nebula-net     iroh Endpoint · pairing · membership · protocols (ALPNs)
  nebula-store   SQLite index (WAL, migrations)
  nebula-core    RelPath · VersionVector · chunker · manifest · conflict rules (pure, no IO)
```

- **UI-agnostic core.** Everything below `nebula-app` knows nothing about GPUI.
  The UI talks to the `Node` only through serializable `Command`s and an `Event`
  stream. In the MVP the node runs in-process. In v0.3 the same messages move
  over a local socket to a background daemon, because Finder/Explorer
  extensions run as separate processes and need IPC anyway. A future mobile or
  CLI front end reuses the same API.
- **Crates are added in the phase that needs them,** not before.

### Stack

| Concern | Choice | Why |
|---|---|---|
| Language | Rust 2024, toolchain pinned in `rust-toolchain.toml` (1.100) | Cross-platform, safe, fast. GPUI tracks the latest stable. |
| UI | **GPUI 0.3 + GPUI Kit 1.0** (`gpui-kit = "1"`) | Native GPU-rendered UI, with about 80 ready-made components (sidebar, table, OTP input, settings, dialogs, notifications, progress) and themes, so there is little custom design work. ADR 0001. |
| Tray / autostart | `tray-icon` (with `ksni` on Linux), `auto-launch` | GPUI has no tray API. Proven together in starlink-tray. |
| Transport | **iroh 1.x** (QUIC, dial by public key) | One stack covers LAN (mDNS lookup), hole punching and relay fallback. It is end-to-end encrypted, and the identity key is the address. ADR 0002. |
| Discovery | `iroh-mdns-address-lookup` (LAN); DNS/pkarr + optional Mainline DHT (v0.2) | LAN works without internet. The DHT avoids depending on any single server. |
| Pairing | SPAKE2 over a `nebula/pair/1` ALPN with a 6-digit code, then a security-word confirmation; invite link/QR with a high-entropy secret (v0.2) | Same idea as the capstone, adapted to iroh. |
| Sync protocol | Own ALPN `nebula/sync/1`, modelled on Syncthing BEP: index exchange with per-device sequence numbers (delta index), version vectors, chunk request/response by BLAKE3 hash | Fits file-tree semantics. The iroh-docs/iroh-blobs crates are pre-1.0 and do not fit file trees. |
| Chunking | Content-defined (port the capstone's LBFS chunker, or `fastcdc` v2020; decided in Phase 1) + BLAKE3 | Small edits to big files send only the changed chunks. |
| Index | `rusqlite` (bundled, WAL) | Proven in the capstone, transactional, crash-safe. |
| File watching | `notify` 9 + `notify-debouncer-full`, plus a periodic rescan | Watchers miss events, and the rescan catches them. |
| Serialization | `serde` + `postcard` (wire), `serde_json` (IPC/debug) | Compact and fast. |
| Errors / logs | `thiserror` (libs), `anyhow` (bins), `tracing` | Standard. |
| Placeholders (v0.3) | macOS File Provider, Windows Cloud Files API, Linux FUSE | The OS-native mechanisms that OneDrive and Dropbox use. |

## Working agreement

- **Versioning:** SemVer. Until 1.0, each roadmap version below is a minor
  release (`v0.1.0`, `v0.2.0` …) and fixes are patches. The protocol has its own
  `PROTOCOL_VERSION`, and peers refuse versions they don't speak.
- **Git:** GitHub flow. `main` is always green and protected: PR required, CI
  must pass, linear history. Branches are named `feat/…`, `fix/…`, `chore/…`,
  `docs/…`. Commit and PR titles use **Conventional Commits** (`feat(sync): …`).
  PRs are squash-merged and their branches deleted.
- **Tracking:** one GitHub milestone per phase, with issues per task. Each
  issue's "Who builds it" field is set when the phase starts; this plan marks
  good hands-on candidates with 🛠.
- **Releases:** tag `vX.Y.Z` on `main`. A release workflow (added in Phase 4)
  builds installers for every OS and attaches them to a GitHub Release.
  `CHANGELOG.md` follows Keep a Changelog.
- **Decisions:** lasting decisions get a short ADR in `docs/decisions/`.
- **Quality gates:** `fmt`, `clippy -D warnings` and tests on macOS, Windows and
  Linux; `cargo-deny` for advisories and licenses (no copyleft dependencies, to
  keep the commercial option open).

## v0.1.0 MVP: LAN sync, with a GUI from day one

**Goal:** two or more of your own computers on the same network sync chosen
folders both ways, driven entirely from the app.

### Phase 0: Foundation ✅ (this PR)

- Workspace, pinned toolchain, lints, CI (3 OSes) and cargo-deny.
- Docs: roadmap, ADRs 0001–0004, README, CLAUDE.md, CHANGELOG.
- `nebula-core` stub, and a `nebula-app` window built with GPUI Kit that
  compiles everywhere.

### Phase 1: Local engine + app shell

*Exit:* the app shows your added folders with a live file count and state,
updated as you edit files.

- `nebula-core`: port and polish `RelPath` (NFC, `/`, reserved names, case
  collisions), `VersionVector` (clock-stamped counters), conflict rules and the
  manifest types, with their property tests. 🛠 *Choose: port the capstone
  chunker or adopt `fastcdc`, then benchmark both.*
- `nebula-store`: SQLite schema v1 (devices, network members, folders, files,
  settings) with migrations. Unlike the capstone, folders get stable IDs and
  every device has a per-device sequence number.
- `nebula-sync`: scanner (racy-mtime window, tombstones only when certain),
  debounced watcher with periodic rescan, and a `.nebulaignore` with simple
  glob rules.
- `nebula-node`: `Node` facade, `Command`/`Event` types, tokio runtime, state
  directory (`NEBULA_HOME` override so two instances can run on one machine).
- App shell: sidebar (Folders · Devices · Activity · Settings); add a folder
  with the native picker; remove a folder; folder detail with files and status;
  light/dark theme.

### Phase 2: Identity, pairing, the device network (LAN)

*Exit:* pair a Mac and a Linux PC with a 6-digit code. A third device paired
with either of them automatically becomes trusted by both.

- `nebula-net`: identity key (0600 file, or the OS keychain later), iroh
  `Endpoint` in LAN mode (mDNS lookup, relays off), and a `Router` with ALPNs.
- Pairing: one device shows a code, the other enters it. They run SPAKE2 bound
  to both EndpointIds, then compare 4 security words. The code expires after
  2 minutes, with 3 attempts and rate limiting.
- 🛠 **Membership:** signed add/remove records gossiped between members. A
  record is accepted only if signed by a current member, and removal is a
  signed tombstone. Every connection checks that the remote key belongs to a
  member before any folder metadata is sent.
- UI: Devices page (online/offline, last seen, rename, remove), pairing dialog
  (OTP input with a countdown), security words confirmation.

### Phase 3: Sync

*Exit:* with three devices, folders converge after random edits, renames,
deletes and offline periods. Conflicts produce a conflict copy and never lose
data.

- `nebula/sync/1`: Hello/ClusterConfig (protocol version, shared folders), an
  Index sent in full on the first connection and as deltas after that (by
  sequence number), and chunk Request/Response with bounded in-flight requests.
- 🛠 **Engine:** the capstone's pure `handle(Input) -> Vec<Output>` state
  machine, split into modules (index, transfers, conflicts, apply).
- Atomic apply: assemble in a temp file, verify, fsync, re-check the disk
  matches the index, rename, then fsync the parent directory. Resumable after
  interruptions.
- Conflicts: version-vector concurrency → newest mtime wins the path, and the
  loser becomes `name (conflict from <device> <date>).ext`. When an edit and a
  delete clash, the edit wins.
- Folder sharing UI: choose which devices mirror each folder; accept or decline
  incoming folder offers.
- Activity feed, per-file progress, conflict list ("open both", "keep this one").
- Tests: proptest convergence across 3 in-process peers, plus a fault-injection
  harness for dropped and corrupted streams.

### Phase 4: Desktop citizen + release v0.1.0

*Exit:* installers for all three OSes are attached to the `v0.1.0` GitHub
Release, and the app runs from the tray at login.

- Keep running when the window closes (`QuitMode::Explicit`). Tray icon with
  status and a menu (Open, Pause, Quit). Autostart toggle. Single instance via
  a local socket.
- Packaging: `.dmg` (macOS), `.exe`/`.msi` (Windows), `.AppImage` + `.deb`
  (Linux). The release workflow builds them on tag. First release unsigned
  (documented), signing arrives in v0.5.
- Settings: device name, start at login, theme, log folder; "Report a bug"
  opens the logs.
- Manual test pass on macOS + EndeavourOS + Windows 11, then tag `v0.1.0`.

## After the MVP

| Version | Theme | Highlights |
|---|---|---|
| **v0.2** | **Internet sync** (top priority) | NAT traversal at zero running cost (relay/discovery strategy decided at the start of v0.2, see "Decisions & open questions"), custom relay setting, DNS/pkarr + DHT discovery. Invite link / QR pairing across networks. Connection badge (direct / relayed / LAN). Headless mode (`nebula` CLI) for an always-on home server or NAS. |
| **v0.3** | **Device browser + on-demand files** | Split the background daemon from the UI over IPC. A "Nebula" location in Finder/Explorer with a folder per device. Placeholders: macOS File Provider (needs a paid Apple Developer account and a signed app extension), Windows Cloud Files API, Linux FUSE. "Always keep on this device" and "Free up space". Basic recency/frequency caching. |
| **v0.4** | **File-manager integration** | Right-click "Add to Nebula", "Share with…" and "Keep offline". Sync status badges. Finder Sync / File Provider actions on macOS. `IExplorerCommand` with a sparse package on Windows 11. Nautilus/Dolphin extensions on Linux. |
| **v0.5** | **Polish & trust** | Signed and notarized builds, auto-update, file version history / Nebula trash, bandwidth limits, pause per folder, selective sync, better conflict UX. |
| **Later** | Research | Bluetooth / Wi-Fi Direct (AWDL) transports (need to check iroh's custom-transport support). Mobile apps (Rust core via `uniffi` + native shells, or GPUI iOS once mature). Smart caching that learns which files you open: heuristics first, an on-device model only if they fall short. Encrypted storage on untrusted peers. |

## Reuse from the capstone

| Capstone piece | Plan |
|---|---|
| `nebula-core` (RelPath, VersionVector, conflict, chunker) | Port almost as-is (Phase 1). It is the best-tested code. |
| `nebula-sync` engine design, scanner, SQLite schema, atomic apply | Port the design and tests, then refactor the 1,400-line engine into modules (Phases 1 and 3). |
| `nebula-node` facade + event API, `docs/ui-contract.md` | Basis for `Command`/`Event`. |
| `nebula-net` (TCP + Noise + SPAKE2 + mDNS) | Replaced by iroh. Keep the pairing flow, security words, and the XXpsk lesson from ADR 0005. |
| Audit lessons | Clock-stamped counters, bounded queues and downloads, tombstones applied first, chunks accepted only from the peer that was asked, duplicate-session rule. |
| Tauri UI | Dropped. |

## Decisions & open questions

**Decided**

- **License (2026-12-15, ADR 0005):** source-available under PolyForm Noncommercial
  1.0.0. It is free for personal, educational, charitable and government use, and
  commercial use needs a paid license (`COMMERCIAL.md`). Contributors agree to
  `CLA.md` once, which keeps commercial licensing and future relicensing possible.
  The repo is public.
- **Name:** keep "Nebula". No trademark ambitions for now.

**Open (decide when the phase needs it)**

1. **Relays and internet discovery (v0.2).** Constraint: zero running cost for the
   maintainer and zero cost for users. Only commercial customers pay. Background:
   - On a LAN (all of v0.1, and the capstone) no relay is involved.
   - Across the internet, devices behind NAT routers can't dial each other. A
     relay mainly introduces them so they can hole-punch a *direct* connection.
     It carries encrypted data only when punching fails.
   - Free options to evaluate:
     - Mainline DHT for discovery
     - n0's public relays (rate-limited, meant for development)
     - "peer relays": a Nebula device reachable from the internet relays for its
       own network (needs a prototype)
     - a backup relay on a free cloud tier
     - business customers run or pay for their own relay
2. **Paid developer accounts.** Apple Developer ($99/yr) is needed for macOS
   signing, notarization and the File Provider extension (v0.3). Windows code
   signing is optional until v0.5. Revisit when those phases start.
3. **Commercial-license contact.** Set up a business email address before
   advertising commercial licenses.

## Risks

| Risk | Mitigation |
|---|---|
| GPUI is pre-1.0: breaking changes, sparse releases | Depend only on `gpui-kit`, which pins a matching GPUI. Commit `Cargo.lock`. Keep the UI layer thin, with all logic in the UI-agnostic crates. |
| Tray icon isn't native to GPUI | Isolate it in one module and test it early on Windows and GNOME. Fallback: move it into the daemon in v0.3. |
| Linux GPU stack variability (Vulkan required) | Test on EndeavourOS (Wayland + X11). Document the requirements. |
| Placeholder APIs are hard and very different per OS | v0.3 is its own release. Do Windows Cloud Files first (pure Rust via `windows`), then macOS File Provider, then FUSE. |
| Sync correctness (conflicts, deletes, renames) | Pure engine, property tests, a fault-injection harness, and porting the capstone's audit fixes. |
| Slow cold CI builds of GPUI (~35 min on Linux/Windows) | rust-cache saved from `main`. If needed, test the UI-agnostic crates without building the app binary. |
