# 0002: Peer transport on iroh

- **Status:** accepted
- **Date:** 2026-12-15

## Context

The capstone used TCP + Noise (snow) + SPAKE2 + mDNS, LAN only. The product must also
sync across the internet behind NATs, without a paid server we must run, and keep the
pinned-key trust model.

## Decision

Use **iroh 1.x** `Endpoint`s. A device's Ed25519 key is its identity and its address
(`EndpointId`). Nebula protocols are separate ALPNs on one `Router`:
`nebula/pair/1`, `nebula/sync/1` (and later `nebula/members/1` if needed). MVP runs in
LAN mode (mDNS address lookup, relays disabled); v0.2 adds NAT traversal and DNS/DHT
lookup. Every accepted connection is checked against the network member list before
any application data.

Build our own sync protocol (BEP-inspired) rather than using iroh-docs / iroh-blobs:
they are pre-1.0 and their data models don't fit file trees with version vectors.

## Alternatives considered

- **Keep TCP + Noise** — we would have to build NAT traversal and relays ourselves.
- **rust-libp2p** — much more assembly; needs our own relays; weaker NAT results in practice.

## Consequences

- QUIC streams replace our framing; Noise and the TCP fault proxy go away (fault tests
  move to stream-level injection).
- Relay dependence for hard NATs: n0 public relays are dev-grade. The zero-cost relay strategy is an open v0.2 decision (ROADMAP).
- iroh minor releases keep the v1 wire contract, so upgrades are cheap.
