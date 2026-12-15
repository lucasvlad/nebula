# 0001: Desktop UI with GPUI + GPUI Kit

- **Status:** accepted
- **Date:** 2026-12-15

## Context

Nebula needs a native-feeling, lightweight desktop app on macOS, Windows and Linux
(folders, devices, pairing, activity, settings, tray). The developer prefers Rust
end-to-end and wants to minimise hand-made UI design.

## Decision

Use **GPUI 0.3** through **GPUI Kit 1.0** (`gpui-kit = "1"`, Apache-2.0), which pins a
matching GPUI release and bundles `gpui-component` (~80 components incl. sidebar,
data table, OTP input, settings, dialogs, notifications, progress, themes). Add
`tray-icon` (+ `ksni` on Linux) and `auto-launch` for tray and login items. Package
with `cargo-packager` or per-OS tools (decided in Phase 4).

## Alternatives considered

- **Tauri 2** — best batteries (bundler, updater, tray, autostart, mobile) but a
  webview + JS/TS frontend, and the capstone already showed it; less native.
- **Slint** — good widgets and mobile, but GPL/commercial licensing and its own DSL.
- **Iced** — no tray, fewer widgets, most styling work.
- **Dioxus** — desktop is webview; native renderer (Blitz) still beta.

## Consequences

- Pre-1.0 API churn: depend only on `gpui-kit`, commit `Cargo.lock`, keep the UI thin.
- GPUI tracks the latest stable Rust, so the toolchain is pinned and bumped deliberately.
- No built-in bundler/updater/tray: Phase 4 owns those.
- Mobile is not covered; the UI-agnostic core keeps that door open (ADR 0003).
