# Nebula

**Your devices, one private network of files.** Nebula keeps chosen folders in sync
across your own computers, peer to peer: no cloud, no account, free for personal use.

> **Status:** early development (pre-v0.1). Nothing to install yet.
> See the [roadmap](docs/ROADMAP.md).

## Planned for v0.1

- Pair your computers with a 6-digit code; pairing one device with any member trusts it network-wide
- Two-way sync of the folders you pick, across macOS, Windows and Linux
- Only changed chunks of big files are sent; conflicts keep both versions, never lose data
- Native desktop app with tray icon

Later: internet sync (v0.2), browse every device's files with on-demand placeholders (v0.3),
right-click integration in Finder / File Explorer (v0.4).

## Building

Requires Rust (the pinned toolchain in `rust-toolchain.toml` is installed automatically by rustup).

```sh
cargo run            # launches the app (binary: nebula)
cargo test --workspace
```

Linux needs Vulkan and the usual X11/Wayland dev packages — see `.github/workflows/ci.yml`
for the exact list. Windows needs the MSVC build tools.

## Project layout

```
crates/
  nebula-core/   pure sync primitives (no IO)
  nebula-app/    GPUI desktop app
docs/
  ROADMAP.md     plan, phases and open decisions
  decisions/     architecture decision records
```

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md). Contributors sign a short
[CLA](CLA.md) by ticking a box in their first pull request.

## License

Nebula is **source-available** under the [PolyForm Noncommercial License 1.0.0](LICENSE.md):
free for personal use, hobby projects, education, charities and government.
Businesses and other commercial use need a commercial license — see [COMMERCIAL.md](COMMERCIAL.md).
