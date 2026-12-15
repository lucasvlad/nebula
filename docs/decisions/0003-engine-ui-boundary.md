# 0003: UI-agnostic engine behind a Command/Event API

- **Status:** accepted
- **Date:** 2026-12-15

## Context

The UI framework may change, mobile may come later, and v0.3 file-manager extensions
(macOS File Provider, Windows Cloud Files, shell extensions) run in separate processes.

## Decision

All logic lives in UI-agnostic crates (`nebula-core`, `-store`, `-net`, `-sync`,
`-node`). The UI interacts only through `nebula-node`'s serializable `Command`s and an
`Event` stream. In the MVP the node runs in-process inside the app; in v0.3 the same
messages are carried over a local socket to a background daemon, which also provides
single-instance.

## Alternatives considered

- **Daemon + IPC from day one** — more moving parts before there is anything to sync.
- **UI calls engine internals directly** — fast to start, painful to split later.

## Consequences

`Command`/`Event` types must stay serde-serializable and free of GPUI types.
