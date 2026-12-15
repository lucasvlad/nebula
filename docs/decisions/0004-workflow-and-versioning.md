# 0004: Workflow, versioning and quality gates

- **Status:** accepted
- **Date:** 2026-12-15

## Decision

- SemVer; each roadmap version is a minor release until 1.0. Separate `PROTOCOL_VERSION`.
- GitHub flow: protected `main`, PRs with green CI, squash merge, linear history.
- Conventional Commits for commit and PR titles; Keep a Changelog.
- One GitHub milestone per roadmap phase; issues per task.
- CI: rustfmt, clippy `-D warnings` and tests on macOS, Windows, Linux; cargo-deny
  (advisories, sources, licenses: no copyleft so a commercial license stays possible).
- Lints: `unsafe_code = "deny"` (not `forbid`: OS integrations in v0.3+ will need
  reviewed `unsafe` in narrow modules), `unwrap_used = "deny"` outside tests.

## Consequences

Solo work still goes through PRs; that keeps history reviewable and CI meaningful.
