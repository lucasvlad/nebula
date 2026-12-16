# 0006: Content-defined chunking with FastCDC 2020, 4/16/64 KiB

- **Status:** accepted
- **Date:** 2026-12-15

## Context

Peers sync a file by exchanging its chunk list and fetching only the chunks
they lack. Boundaries must come from the content (not fixed offsets) so an
insertion changes only nearby chunks. The chunker must stream large files
with flat memory. The roadmap left two candidates open (issue #6):

- the capstone's LBFS-style chunker: a polynomial rolling hash over a 48-byte
  window, 2/8/64 KiB (capstone ADR 0002);
- FastCDC 2020 from the `fastcdc` crate (gear hash, normalized chunking).

We measured both with `cargo run --release -p nebula-core --example chunk_bench`
(Apple M3, single thread, pseudo-random data; throughput numbers are best of
3 and vary by about 10% between runs). `nc` is FastCDC's normalization level.
"cut+BLAKE3" hashes every chunk, as the real reader does; BLAKE3 alone on one
256 MiB buffer runs at about 1.7 GiB/s.

**Throughput and size distribution, 256 MiB:**

| chunker | cut MiB/s | cut+BLAKE3 MiB/s | mean | stddev | largest |
|---|---|---|---|---|---|
| rolling 2K/8K/64K (capstone) | 1123 | 655 | 8135 | 6054 | 65536 |
| fastcdc 2K/8K/64K nc1 | 2782 | 1012 | 9940 | 4812 | 46619 |
| fastcdc 2K/8K/64K nc2 | 2838 | 1061 | 9334 | 2805 | 27005 |
| rolling 4K/16K/128K | 1152 | 706 | 16256 | 12254 | 125911 |
| fastcdc 4K/16K/64K nc1 | 2814 | 1101 | 19942 | 9763 | 65536 |
| **fastcdc 4K/16K/64K nc2** | **2833** | **1103** | **18687** | **5535** | **55128** |
| fastcdc 8K/32K/128K nc2 | 2849 | 1095 | 37460 | 11009 | 124137 |
| rolling 16K/64K/512K | 966 | 693 | 65012 | 49232 | 524288 |
| fastcdc 16K/64K/256K nc2 | 2628 | 1053 | 75129 | 22247 | 212172 |

**Delta efficiency, 100 MiB:** new chunks a peer must fetch (and their bytes)
after one edit. The flip column is the mean over 16 single-byte flips spread
over the middle half of the file. "Index" is 36 bytes (hash + length) per
chunk, per GiB of data.

| chunker | chunks | 1-byte flip | insert 1 byte at start | append 1 MiB | index / GiB |
|---|---|---|---|---|---|
| rolling 2K/8K/64K | 12699 | 1.06 (17.8 KiB) | 1 (17.3 KiB) | 3 (62.3 KiB) | 4.5 MiB |
| fastcdc 2K/8K/64K nc2 | 11224 | 1.00 (10.3 KiB) | 1 (10.5 KiB) | 3 (25.2 KiB) | 3.9 MiB |
| rolling 4K/16K/128K | 6289 | 1.00 (32.4 KiB) | 1 (17.3 KiB) | 3 (62.3 KiB) | 2.2 MiB |
| fastcdc 4K/16K/64K nc1 | 5227 | 1.00 (26.5 KiB) | 1 (24.4 KiB) | 3 (41.5 KiB) | 1.8 MiB |
| **fastcdc 4K/16K/64K nc2** | **5609** | **1.00 (21.1 KiB)** | **1 (14.3 KiB)** | **3 (48.7 KiB)** | **2.0 MiB** |
| fastcdc 8K/32K/128K nc2 | 2824 | 1.00 (42.1 KiB) | 1 (73.3 KiB) | 3 (118.1 KiB) | 1.0 MiB |
| rolling 16K/64K/512K | 1622 | 1.00 (102.7 KiB) | 1 (42.6 KiB) | 2 (128.3 KiB) | 0.6 MiB |
| fastcdc 16K/64K/256K nc2 | 1408 | 1.00 (86.0 KiB) | 1 (88.6 KiB) | 2 (139.0 KiB) | 0.5 MiB |

(The "append" count includes the old last chunk, which was cut at end of file
and is now longer, plus the new data.) All-zero input has no boundaries in
either algorithm and is cut at the maximum size.

Both algorithms resynchronize after one chunk, so they are equal on chunk
counts. FastCDC is about 2.5x faster at finding boundaries and 1.6x faster
end to end with hashing, and normalization (nc2) narrows the size spread to
half of the rolling hash's. A tighter spread means fewer large chunks, and a
random edit lands in a chunk with probability proportional to its size, so
fewer bytes are resent per edit at the same mean.

**Average size.** Small chunks make edits cheaper; large chunks shrink the
chunk index (SQLite rows) and the chunk list a peer downloads before it can
diff. A 1-byte edit to a 1 GiB file costs, at 8 KiB average, about 4 MiB of
chunk list plus 10 KiB of data; at 16 KiB, 2 MiB plus 21 KiB; at 64 KiB,
0.5 MiB plus 86 KiB. Until chunk lists are diffed instead of resent, the list
dominates for large files, which argues against 8 KiB. 64 KiB loses most of
the benefit for the typical documents and source files we sync. 16 KiB halves
the index of the capstone's 8 KiB and keeps per-edit cost around 20 KiB.

## Decision

- **Algorithm:** FastCDC 2020 via the `fastcdc` crate (`v2020::cut`, default
  gear table, no seed), normalization level 2.
- **Parameters:** min 4 KiB, average 16 KiB, max 64 KiB. Measured mean on
  random data is about 18.7 KiB.
- **Chunk IDs:** BLAKE3 of the chunk bytes.
- **Streaming:** `nebula_core::chunker::ChunkReader` reads any `impl Read`
  through one fixed `2 * max` (128 KiB) buffer whatever the file length, and
  also returns the whole-file BLAKE3 hash, so a scan reads each file once.
  `chunk_all(&[u8])` does the same for an in-memory buffer.
- **Protocol:** the algorithm, gear table, normalization level and the three
  sizes are part of the protocol. Peers that disagree produce different chunk
  lists for the same file and dedupe nothing. Changing any of them requires a
  `PROTOCOL_VERSION` bump. The test `boundaries_are_stable` pins the boundaries
  of a fixed input, so a `fastcdc` upgrade that moves them fails CI.

## Alternatives considered

- **Port the capstone rolling hash** — correct and well tested, but 2.5x
  slower to cut and a wider size spread (more bytes per edit at the same mean).
  Its advantage was "we wrote it ourselves", which was a capstone requirement,
  not ours.
- **8 KiB average (capstone, LBFS)** — about 2x the index and chunk-list size
  of 16 KiB for 10 KiB less data per edit.
- **32 or 64 KiB average** — smaller indexes, but 2–4x the bytes per small
  edit. Reconsider if chunk lists of very large files become a bottleneck.
- **Chunk size scaled by file size** (as Syncthing scales block size) — keeps
  chunk counts flat for huge files, but makes parameters per-file protocol
  state and loses dedupe between files of different size tiers.
- **Normalization level 1 (crate default)** — slightly fewer chunks but a wider
  spread and more bytes per edit than level 2.
- **Vendoring the FastCDC cut loop** — about 60 lines, would remove the
  dependency on the crate's stability; the golden test covers that risk for
  now. Revisit if `fastcdc` ever changes boundaries.

## Consequences

- Hashing, not cutting, is now the bottleneck (cut runs at ~2.8 GiB/s);
  disk reads will dominate on most machines anyway.
- The 64 KiB max bounds the size of any single chunk transfer, which the sync
  protocol can enforce on peer messages.
- `fastcdc` (MIT, no default dependencies) is a protocol-relevant dependency:
  upgrades need the golden test to stay green.
- Follow-up: send chunk-list diffs (or a tree of chunk lists) for very large
  files so the list cost no longer grows with file size.
- Chunk hashes are `blake3::Hash` for now; they move to the shared `Digest`
  type when it lands in `nebula-core`.
