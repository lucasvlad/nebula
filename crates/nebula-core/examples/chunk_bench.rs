//! Compares the two content-defined chunker candidates from ADR 0006.
//!
//! ```sh
//! cargo run --release -p nebula-core --example chunk_bench
//! ```
//!
//! Candidates: the capstone's LBFS-style polynomial rolling hash (copied
//! below, verbatim in behaviour) and FastCDC 2020 from the `fastcdc` crate.
//! Measures throughput on 256 MiB of random data, the chunk-size
//! distribution, how many chunks change after edits to a 100 MiB file, and
//! the index size for each average chunk size.

#![allow(clippy::cast_precision_loss)]

use std::collections::HashSet;
use std::time::Instant;

use fastcdc::v2020::{self, Normalization};

const MIB: usize = 1 << 20;
const KIB: usize = 1 << 10;

/// Deterministic xorshift64 bytes.
fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.truncate(len);
    out
}

trait Cut {
    fn name(&self) -> String;
    /// `buf` starts at a boundary; returns the first chunk's length.
    fn cut(&self, buf: &[u8]) -> usize;
}

// ---- Candidate 1: capstone LBFS-style rolling hash ----

const WINDOW: usize = 48;
const BASE: u64 = 0x5851_F42D_4C95_7F2D;
const BASE_POW_W: u64 = {
    let mut p: u64 = 1;
    let mut i = 0;
    while i < WINDOW {
        p = p.wrapping_mul(BASE);
        i += 1;
    }
    p
};
const TABLE: [u64; 256] = {
    let mut table = [0u64; 256];
    let mut state: u64 = 0x6E65_6275_6C61_0001;
    let mut i = 0;
    while i < 256 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        table[i] = z ^ (z >> 31);
        i += 1;
    }
    table
};

struct Rolling {
    min: usize,
    avg: usize,
    max: usize,
    threshold: u32,
}

impl Rolling {
    fn new(min: usize, avg: usize, max: usize) -> Self {
        let span = (avg - min) as u64;
        Self {
            min,
            avg,
            max,
            threshold: u32::try_from(u64::from(u32::MAX) / span).unwrap_or(u32::MAX),
        }
    }
}

impl Cut for Rolling {
    fn name(&self) -> String {
        format!(
            "rolling {}/{}/{}",
            kib(self.min),
            kib(self.avg),
            kib(self.max)
        )
    }

    fn cut(&self, buf: &[u8]) -> usize {
        let end = buf.len().min(self.max);
        if end <= self.min {
            return end;
        }
        let start = self.min.saturating_sub(WINDOW);
        let mut h: u64 = 0;
        for i in start..end {
            h = h
                .wrapping_mul(BASE)
                .wrapping_add(TABLE[usize::from(buf[i])]);
            if i >= start + WINDOW {
                let out = TABLE[usize::from(buf[i - WINDOW])];
                h = h.wrapping_sub(out.wrapping_mul(BASE_POW_W));
            }
            if i + 1 >= self.min && ((h >> 32) as u32) < self.threshold {
                return i + 1;
            }
        }
        end
    }
}

// ---- Candidate 2: FastCDC 2020 (fastcdc crate) ----

struct Fast {
    min: usize,
    avg: usize,
    max: usize,
    level: Normalization,
    mask_s: u64,
    mask_l: u64,
}

impl Fast {
    fn new(min: usize, avg: usize, max: usize, level: Normalization) -> Self {
        let (mask_s, mask_l) = v2020::select_masks(avg, level);
        Self {
            min,
            avg,
            max,
            level,
            mask_s,
            mask_l,
        }
    }
}

impl Cut for Fast {
    fn name(&self) -> String {
        format!(
            "fastcdc {}/{}/{} nc{}",
            kib(self.min),
            kib(self.avg),
            kib(self.max),
            self.level.bits()
        )
    }

    fn cut(&self, buf: &[u8]) -> usize {
        let (_, n) = v2020::cut(
            buf,
            self.min,
            self.avg,
            self.max,
            self.mask_s,
            self.mask_l,
            self.mask_s << 1,
            self.mask_l << 1,
        );
        n
    }
}

// ---- Harness ----

fn kib(n: usize) -> String {
    if n.is_multiple_of(KIB) {
        format!("{}K", n / KIB)
    } else {
        format!("{n}")
    }
}

fn lengths(c: &dyn Cut, data: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let n = c.cut(&data[pos..]);
        assert!(n > 0);
        out.push(n);
        pos += n;
    }
    out
}

fn hashes(c: &dyn Cut, data: &[u8]) -> Vec<([u8; 32], usize)> {
    let mut pos = 0;
    lengths(c, data)
        .into_iter()
        .map(|n| {
            let h = *blake3::hash(&data[pos..pos + n]).as_bytes();
            pos += n;
            (h, n)
        })
        .collect()
}

/// New chunks (absent from `old`) in `new`: (count, bytes).
fn changed(old: &[([u8; 32], usize)], new: &[([u8; 32], usize)]) -> (usize, usize) {
    let set: HashSet<_> = old.iter().map(|(h, _)| *h).collect();
    new.iter()
        .filter(|(h, _)| !set.contains(h))
        .fold((0, 0), |(c, b), (_, n)| (c + 1, b + n))
}

const FLIPS: usize = 16;

/// Flips one byte at `FLIPS` positions spread over `base` (one of them the
/// middle), one edit at a time; mean new chunks and bytes per edit.
fn flips(c: &dyn Cut, old: &[([u8; 32], usize)], base: &[u8]) -> String {
    let mut edited = base.to_vec();
    let (mut k, mut b) = (0, 0);
    for i in 0..FLIPS {
        let pos = base.len() / 2 + i * (base.len() / 2 / FLIPS) - base.len() / 4;
        edited[pos] ^= 0xff;
        let (dk, db) = changed(old, &hashes(c, &edited));
        edited[pos] ^= 0xff;
        k += dk;
        b += db;
    }
    format!(
        "{:.2} ({:.1} KiB)",
        k as f64 / FLIPS as f64,
        b as f64 / FLIPS as f64 / KIB as f64
    )
}

fn throughput(c: &dyn Cut, data: &[u8]) -> (f64, f64) {
    let mb = data.len() as f64 / MIB as f64;
    let best = |f: &dyn Fn() -> usize| {
        (0..3)
            .map(|_| {
                let t = Instant::now();
                std::hint::black_box(f());
                t.elapsed().as_secs_f64()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let cut_only = best(&|| lengths(c, data).len());
    let with_hash = best(&|| hashes(c, data).len());
    (mb / cut_only, mb / with_hash)
}

fn main() {
    let big = random_bytes(256 * MIB, 1);
    let base = random_bytes(100 * MIB, 2);
    let mut prepended = vec![0x42];
    prepended.extend_from_slice(&base);
    let mut appended = base.clone();
    appended.extend_from_slice(&random_bytes(MIB, 3));

    let candidates: Vec<Box<dyn Cut>> = vec![
        Box::new(Rolling::new(2 * KIB, 8 * KIB, 64 * KIB)),
        Box::new(Fast::new(2 * KIB, 8 * KIB, 64 * KIB, Normalization::Level1)),
        Box::new(Fast::new(2 * KIB, 8 * KIB, 64 * KIB, Normalization::Level2)),
        Box::new(Rolling::new(4 * KIB, 16 * KIB, 128 * KIB)),
        Box::new(Fast::new(
            4 * KIB,
            16 * KIB,
            64 * KIB,
            Normalization::Level1,
        )),
        Box::new(Fast::new(
            4 * KIB,
            16 * KIB,
            64 * KIB,
            Normalization::Level2,
        )),
        Box::new(Fast::new(
            8 * KIB,
            32 * KIB,
            128 * KIB,
            Normalization::Level2,
        )),
        Box::new(Rolling::new(16 * KIB, 64 * KIB, 512 * KIB)),
        Box::new(Fast::new(
            16 * KIB,
            64 * KIB,
            256 * KIB,
            Normalization::Level2,
        )),
    ];

    let hash_only = {
        let t = Instant::now();
        std::hint::black_box(blake3::hash(&big));
        256.0 / t.elapsed().as_secs_f64()
    };
    println!("BLAKE3 alone (one call, 256 MiB): {hash_only:.0} MiB/s\n");

    println!("## Throughput and size distribution (256 MiB random)\n");
    println!(
        "| chunker | cut MiB/s | cut+BLAKE3 MiB/s | chunks | min | mean | max | stddev | at max |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for c in &candidates {
        let (cut, both) = throughput(c.as_ref(), &big);
        let lens = lengths(c.as_ref(), &big);
        let n = lens.len() as f64;
        let mean = big.len() as f64 / n;
        let var = lens.iter().map(|&l| (l as f64 - mean).powi(2)).sum::<f64>() / n;
        let body = &lens[..lens.len() - 1];
        let max_len = lens.iter().max().copied().unwrap_or(0);
        let at_max = body.iter().filter(|&&l| l == max_len).count();
        println!(
            "| {} | {cut:.0} | {both:.0} | {} | {} | {mean:.0} | {} | {:.0} | {at_max} |",
            c.name(),
            lens.len(),
            body.iter().min().copied().unwrap_or(0),
            max_len,
            var.sqrt(),
        );
    }

    println!("\n## Delta efficiency (100 MiB random): new chunks / total, bytes to send\n");
    println!(
        "| chunker | chunks | 1-byte flip (mean of {FLIPS}) | insert 1 byte at start | append 1 MiB | index per GiB |"
    );
    println!("|---|---|---|---|---|---|");
    for c in &candidates {
        let old = hashes(c.as_ref(), &base);
        let cell = |new: &[u8]| {
            let new = hashes(c.as_ref(), new);
            let (k, b) = changed(&old, &new);
            format!("{k}/{} ({:.1} KiB)", new.len(), b as f64 / KIB as f64)
        };
        // 32-byte hash + 4-byte length per chunk.
        let per_gib = (old.len() as f64 * 1024.0 / 100.0) * 36.0 / KIB as f64;
        println!(
            "| {} | {} | {} | {} | {} | {per_gib:.0} KiB |",
            c.name(),
            old.len(),
            flips(c.as_ref(), &old, &base),
            cell(&prepended),
            cell(&appended),
        );
    }

    let zeros = vec![0u8; 64 * MIB];
    println!("\n## All-zero input (64 MiB)\n");
    for c in &candidates {
        let lens = lengths(c.as_ref(), &zeros);
        println!("- {}: {} chunks", c.name(), lens.len());
    }
}
