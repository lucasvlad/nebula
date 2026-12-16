# 0005: Source-available license with a CLA

- **Status:** accepted
- **Date:** 2026-12-15

## Context

Goals: public repository (portfolio, community), outside contributions, always free for
personal use, and the ability to sell Nebula to businesses. Nobody should be able to take
the code, change a line and sell it.

## Decision

- License the project under **PolyForm Noncommercial 1.0.0** (`LICENSE.md`, SPDX
  `PolyForm-Noncommercial-1.0.0`). Personal, educational, charitable and government use
  is free; commercial use requires a separate commercial license (`COMMERCIAL.md`).
- Contributors accept a **CLA** (`CLA.md`) granting the maintainer the right to
  sublicense contributions under any terms, including commercial ones and future
  relicensing. Acceptance is a ticked box in the PR template, checked by the `CLA`
  workflow (read-only, `pull_request` event). The maintainer and bots are exempt.
- Dependencies must stay non-copyleft (enforced by cargo-deny) so commercial licensing
  remains possible.

## Alternatives considered

- **MIT / Apache-2.0** — anyone could sell it; no B2B leverage.
- **AGPL-3.0 + CLA + paid business features (open core)** — real open source, but
  businesses could use the core commercially for free.
- **BSL 1.1 / FSL** — FSL allows commercial internal use; BSL works but is more
  complex than needed now. Can be revisited thanks to the CLA.
- **CLA Assistant (hosted) / CLA Assistant Lite action** — the Lite action is archived;
  a checkbox check avoids third-party code with write tokens.

## Consequences

- "Source-available", not OSI open source: some distro repos (Debian, Fedora) won't
  package it; Flatpak/AUR/direct downloads are fine.
- Commercial licenses need a contact channel and, before the first sale, a legal review.
