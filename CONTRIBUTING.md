# Contributing to Nebula

Contributions are very welcome — bug reports, ideas, docs and code.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on the approach.
- Read [`docs/ROADMAP.md`](docs/ROADMAP.md) for where the project is headed, and
  [`CLAUDE.md`](CLAUDE.md) for code style and cross-platform rules (it doubles as the style guide).

## License and CLA

Nebula is source-available under the [PolyForm Noncommercial License](LICENSE.md) and is
also offered under commercial licenses (see [COMMERCIAL.md](COMMERCIAL.md)). To make that
possible, every contributor agrees to the [Contributor License Agreement](CLA.md) once:
tick the CLA box in the pull request template. You keep the copyright to your work.
A CI check fails until the box is ticked.

## Workflow

1. Fork, then branch: `feat/<area>`, `fix/<thing>`, `docs/<thing>`.
2. Keep PRs focused. Use a [Conventional Commit](https://www.conventionalcommits.org/) title,
   e.g. `fix(sync): keep both versions on delete/edit conflict`.
3. Before pushing:

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Add a line to `CHANGELOG.md` under *Unreleased* for user-visible changes.
5. CI must pass on macOS, Windows and Linux. PRs are squash-merged.
