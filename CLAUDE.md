# Nebula — notes for Claude Code

Peer-to-peer file sync desktop app in Rust (GPUI UI, iroh transport).
**Read `docs/ROADMAP.md` before starting a phase** — it is the plan; update it in the same
PR when the plan changes. Lasting decisions get an ADR in `docs/decisions/`.

The capstone prototype lives at `~/Desktop/School/Fall 2026/Capstone/nebula`
(GitHub: `lucasvlad/nebula-capstone`). Port from it where the roadmap says so; don't copy blindly.

## Commands

```sh
cargo run                                            # the app (bin `nebula`)
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Run fmt, clippy and tests before every commit. CI runs them on macOS, Windows and Linux.

## Git workflow

- Never commit to `main`. Branch `feat/<area>`, `fix/<thing>`, `chore/<thing>`, `docs/<thing>`.
- Conventional Commit titles (`feat(sync): …`). One focused PR per task; squash-merge.
- Merge only with green CI: `gh pr checks N --watch && gh pr merge N --squash --delete-branch`.
- Update `CHANGELOG.md` (Unreleased) in user-visible PRs.
- License: PolyForm Noncommercial + commercial (ADR 0005). Never add copyleft dependencies;
  `cargo deny check` enforces it. Outside contributors must tick the CLA box (CLA workflow).
- Who builds each task is decided per phase with Lucas. When Lucas is building a piece,
  don't implement it — review, explain, scaffold tests or interfaces only if asked.
- Stop at phase exits with a short report and concrete things to test by hand.

## Code style

- Minimal and tightly scoped; no speculative abstraction. Add crates when a phase needs them.
- No `unwrap` outside tests; avoid `expect`. Libraries use `thiserror`, binaries `anyhow`.
- `unsafe` is denied workspace-wide; OS-integration modules may allow it locally with a `// SAFETY:` note.
- `nebula-core` stays pure (no IO, no network) and property-tested.
- UI-agnostic crates must not depend on GPUI. The app talks to the engine only via
  `nebula-node` `Command`s / `Event`s (ADR 0003).
- Treat every peer message as hostile: bounded sizes, path validation, verify chunk hashes before writing.

## Cross-platform rules

- Paths stored as normalised UTF-8, `/`-separated, NFC. Reject absolute, `..`, Windows-reserved
  names, escaping symlinks. Detect case-only collisions.
- Never trust mtime alone. Writes go to a temp file, then atomic rename (+ fsync).

## GPUI notes

- Depend on `gpui-kit` only (it pins GPUI); the one exception is `gpui_platform` on Linux, to
  enable the `wayland` feature. Use `gpui_kit::*`, `gpui_kit::component::…`.
- GPUI tracks latest stable Rust; the toolchain is pinned in `rust-toolchain.toml`.
- Check APIs against the sources in `~/.cargo/registry/src/*/gpui-0.3.0` and
  `gpui-component-1.0.0` rather than memory; they changed a lot in late 2026.
