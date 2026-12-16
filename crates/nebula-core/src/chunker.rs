//! Content-defined chunking (FastCDC 2020, see ADR 0006).
//!
//! Chunk boundaries are picked from the content itself by a gear rolling
//! hash, so an insertion only changes the chunks around it instead of
//! shifting every block after it. Each chunk is identified by its BLAKE3
//! hash.
//!
//! The parameters below and the `fastcdc` gear table are part of the
//! protocol: peers that disagree on them produce different chunk lists for
//! the same file. Changing any of them needs a `PROTOCOL_VERSION` bump.

use std::io::{self, ErrorKind, Read};

use fastcdc::v2020::{self, Normalization};

/// Smallest chunk, except for the last chunk of a stream.
pub const MIN_SIZE: usize = 4 * 1024;
/// Target average chunk size (FastCDC's measured mean on random data is
/// about 18.7 KiB with these settings, see ADR 0006).
pub const AVG_SIZE: usize = 16 * 1024;
/// Largest chunk. Bounds the reader's buffer and any single chunk transfer.
pub const MAX_SIZE: usize = 64 * 1024;
/// FastCDC normalization level: how tightly sizes cluster around the average.
const NORMALIZATION: Normalization = Normalization::Level2;

/// One chunk of a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chunk {
    /// Byte offset of the chunk in the stream.
    pub offset: u64,
    /// Length in bytes, `1..=MAX_SIZE`.
    pub len: u32,
    /// BLAKE3 hash of the chunk's bytes.
    pub hash: blake3::Hash,
}

/// Precomputed FastCDC masks for the fixed parameters.
#[derive(Debug, Clone, Copy)]
struct Masks {
    small: u64,
    large: u64,
}

impl Masks {
    fn new() -> Self {
        let (small, large) = v2020::select_masks(AVG_SIZE, NORMALIZATION);
        Self { small, large }
    }

    /// Length of the first chunk of `buf`, which starts at a chunk boundary
    /// and holds at least `MAX_SIZE` bytes unless it is the end of the
    /// stream. Returns `1..=buf.len()` for non-empty `buf`.
    fn cut(self, buf: &[u8]) -> usize {
        let (_, n) = v2020::cut(
            buf,
            MIN_SIZE,
            AVG_SIZE,
            MAX_SIZE,
            self.small,
            self.large,
            self.small << 1,
            self.large << 1,
        );
        n
    }
}

/// Chunks an in-memory buffer.
pub fn chunk_all(data: &[u8]) -> Vec<Chunk> {
    let masks = Masks::new();
    let mut chunks = Vec::with_capacity(data.len() / AVG_SIZE + 1);
    let mut pos = 0;
    while pos < data.len() {
        let n = masks.cut(&data[pos..]).clamp(1, data.len() - pos);
        let bytes = &data[pos..pos + n];
        chunks.push(Chunk {
            offset: pos as u64,
            // `n <= MAX_SIZE`, which fits in a u32.
            len: n as u32,
            hash: blake3::hash(bytes),
        });
        pos += n;
    }
    chunks
}

/// Streams chunks out of a reader with memory bounded by [`MAX_SIZE`]: it
/// holds one buffer of `2 * MAX_SIZE` bytes whatever the stream length.
///
/// Also hashes the whole stream, so a scanner gets the file hash and its
/// chunk list in one pass (see [`ChunkReader::finish`]).
#[derive(Debug)]
pub struct ChunkReader<R> {
    reader: R,
    masks: Masks,
    buf: Box<[u8]>,
    /// Unconsumed bytes are `buf[start..end]`.
    start: usize,
    end: usize,
    eof: bool,
    offset: u64,
    hasher: blake3::Hasher,
}

impl<R: Read> ChunkReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            masks: Masks::new(),
            buf: vec![0; 2 * MAX_SIZE].into_boxed_slice(),
            start: 0,
            end: 0,
            eof: false,
            offset: 0,
            hasher: blake3::Hasher::new(),
        }
    }

    /// Ensures at least `MAX_SIZE` unconsumed bytes are buffered, or EOF.
    fn fill(&mut self) -> io::Result<()> {
        if self.eof || self.end - self.start >= MAX_SIZE {
            return Ok(());
        }
        self.buf.copy_within(self.start..self.end, 0);
        self.end -= self.start;
        self.start = 0;
        while self.end < MAX_SIZE {
            match self.reader.read(&mut self.buf[self.end..]) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(n) => self.end += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The next chunk and its bytes, or `None` at the end of the stream.
    pub fn next_chunk(&mut self) -> io::Result<Option<(Chunk, &[u8])>> {
        self.fill()?;
        let avail = &self.buf[self.start..self.end];
        if avail.is_empty() {
            return Ok(None);
        }
        let n = self.masks.cut(avail).clamp(1, avail.len());
        let bytes = &self.buf[self.start..self.start + n];
        self.start += n;
        self.hasher.update(bytes);
        let chunk = Chunk {
            offset: self.offset,
            // `n <= MAX_SIZE`, which fits in a u32.
            len: n as u32,
            hash: blake3::hash(bytes),
        };
        self.offset += n as u64;
        Ok(Some((chunk, bytes)))
    }

    /// Bytes chunked so far and the BLAKE3 hash of all of them. After the
    /// last chunk this is the stream's length and content hash.
    pub fn finish(self) -> (u64, blake3::Hash) {
        (self.offset, self.hasher.finalize())
    }
}

impl<R: Read> Iterator for ChunkReader<R> {
    type Item = io::Result<Chunk>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_chunk()
            .map(|c| c.map(|(chunk, _)| chunk))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use proptest::prelude::*;

    use super::*;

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

    fn hashes(data: &[u8]) -> Vec<blake3::Hash> {
        chunk_all(data).iter().map(|c| c.hash).collect()
    }

    /// Chunks via `ChunkReader`, returning chunks and their bytes.
    fn stream(reader: impl Read) -> (Vec<Chunk>, Vec<Vec<u8>>) {
        let mut cr = ChunkReader::new(reader);
        let (mut chunks, mut bytes) = (Vec::new(), Vec::new());
        while let Some((c, b)) = cr.next_chunk().unwrap() {
            chunks.push(c);
            bytes.push(b.to_vec());
        }
        (chunks, bytes)
    }

    fn assert_well_formed(chunks: &[Chunk], data: &[u8]) {
        let mut offset = 0u64;
        for (i, c) in chunks.iter().enumerate() {
            let len = c.len as usize;
            assert_eq!(c.offset, offset, "chunk {i} offset");
            assert!((1..=MAX_SIZE).contains(&len), "chunk {i} len {len}");
            if i + 1 < chunks.len() {
                assert!(len >= MIN_SIZE, "chunk {i} len {len} < min");
            }
            let start = c.offset as usize;
            assert_eq!(c.hash, blake3::hash(&data[start..start + len]));
            offset += u64::from(c.len);
        }
        assert_eq!(offset, data.len() as u64);
    }

    /// Returns at most `sizes[k]` bytes per read (cycling), and reports
    /// `Interrupted` for every read whose size is 0.
    struct Trickle<'a> {
        data: &'a [u8],
        sizes: Vec<usize>,
        k: usize,
    }

    impl Read for Trickle<'_> {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let want = self.sizes[self.k % self.sizes.len()];
            self.k += 1;
            if want == 0 {
                return Err(io::Error::from(ErrorKind::Interrupted));
            }
            let n = want.min(out.len()).min(self.data.len());
            out[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    #[test]
    fn empty_input() {
        assert!(chunk_all(&[]).is_empty());
        let mut cr = ChunkReader::new(&[][..]);
        assert!(cr.next_chunk().unwrap().is_none());
        assert_eq!(cr.finish(), (0, blake3::hash(&[])));
    }

    #[test]
    fn input_smaller_than_min_is_one_chunk() {
        for len in [1, 100, MIN_SIZE - 1, MIN_SIZE] {
            let data = random_bytes(len, 9);
            let chunks = chunk_all(&data);
            assert_eq!(chunks.len(), 1, "len {len}");
            assert_eq!(chunks[0].len as usize, len);
            assert_eq!(chunks[0].hash, blake3::hash(&data));
            assert_eq!(stream(&data[..]).0, chunks);
        }
    }

    #[test]
    fn deterministic() {
        let data = random_bytes(1 << 20, 1);
        assert_eq!(chunk_all(&data), chunk_all(&data));
    }

    /// The boundaries are part of the protocol: this pins them, so a
    /// `fastcdc` upgrade (or a parameter change) that moves them fails here.
    #[test]
    fn boundaries_are_stable() {
        let data = random_bytes(1 << 20, 42);
        let chunks = chunk_all(&data);
        let lens: Vec<u32> = chunks.iter().map(|c| c.len).collect();
        let mut all = blake3::Hasher::new();
        for c in &chunks {
            all.update(c.hash.as_bytes());
        }
        assert_eq!(lens.len(), GOLDEN_COUNT, "{lens:?}");
        assert_eq!(&lens[..8], GOLDEN_FIRST_LENS);
        assert_eq!(all.finalize().to_hex().as_str(), GOLDEN_LIST_HASH);
    }

    const GOLDEN_COUNT: usize = 51;
    const GOLDEN_FIRST_LENS: &[u32] = &[31051, 16893, 18488, 18908, 20229, 18330, 17499, 19756];
    const GOLDEN_LIST_HASH: &str =
        "626ea9426e5310e70f9d2c859f06c4ea4f38834a8d8f2f3e2d066e5a6b2454dd";

    #[test]
    fn streaming_matches_in_memory() {
        let data = random_bytes(4 << 20, 2);
        let (chunks, bytes) = stream(&data[..]);
        assert_eq!(chunks, chunk_all(&data));
        assert_eq!(bytes.concat(), data);
        assert_well_formed(&chunks, &data);
    }

    #[test]
    fn finish_reports_length_and_content_hash() {
        let data = random_bytes(300_000, 3);
        let mut cr = ChunkReader::new(&data[..]);
        while cr.next_chunk().unwrap().is_some() {}
        assert_eq!(cr.finish(), (data.len() as u64, blake3::hash(&data)));
    }

    #[test]
    fn low_entropy_input_is_cut_at_max() {
        let data = vec![0u8; 1 << 20];
        let chunks = chunk_all(&data);
        assert_well_formed(&chunks, &data);
        assert!(chunks.iter().all(|c| c.len as usize == MAX_SIZE));
    }

    #[test]
    fn average_size_near_target() {
        let data = random_bytes(16 << 20, 4);
        let avg = data.len() / chunk_all(&data).len();
        assert!((AVG_SIZE..=AVG_SIZE * 3 / 2).contains(&avg), "avg {avg}");
    }

    #[test]
    fn insert_at_start_changes_only_first_chunks() {
        let data = random_bytes(4 << 20, 5);
        let mut shifted = vec![0x42];
        shifted.extend_from_slice(&data);
        let (old, new) = (hashes(&data), hashes(&shifted));
        let old_set: HashSet<_> = old.iter().collect();
        let fresh = new.iter().take_while(|h| !old_set.contains(h)).count();
        assert!((1..=2).contains(&fresh), "{fresh} new leading chunks");
        // Everything after the new leading chunks is the old tail, unchanged.
        assert_eq!(new[fresh..], old[old.len() - (new.len() - fresh)..]);
        assert!(new.len() - fresh >= old.len() - 2);
    }

    #[test]
    fn one_byte_edit_changes_few_chunks() {
        let data = random_bytes(4 << 20, 6);
        let mut edited = data.clone();
        edited[data.len() / 2] ^= 0xff;
        let old: HashSet<_> = hashes(&data).into_iter().collect();
        let changed = hashes(&edited).iter().filter(|h| !old.contains(h)).count();
        assert!((1..=2).contains(&changed), "{changed} chunks changed");
    }

    #[test]
    fn append_keeps_all_but_the_last_chunk() {
        let data = random_bytes(4 << 20, 7);
        let mut longer = data.clone();
        longer.extend_from_slice(&random_bytes(100_000, 8));
        let (old, new) = (hashes(&data), hashes(&longer));
        assert_eq!(new[..old.len() - 1], old[..old.len() - 1]);
    }

    /// A reader that produces `remaining` pseudo-random bytes on the fly.
    struct Endless {
        remaining: u64,
        x: u64,
    }

    impl Read for Endless {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let n = out
                .len()
                .min(usize::try_from(self.remaining).unwrap_or(usize::MAX));
            for b in &mut out[..n] {
                self.x ^= self.x << 13;
                self.x ^= self.x >> 7;
                self.x ^= self.x << 17;
                *b = self.x as u8;
            }
            self.remaining -= n as u64;
            Ok(n)
        }
    }

    #[test]
    fn streaming_memory_is_bounded() {
        let len = 64 << 20;
        let mut cr = ChunkReader::new(Endless {
            remaining: len,
            x: 11,
        });
        let buf_ptr = cr.buf.as_ptr();
        let mut count = 0u64;
        while let Some((c, bytes)) = cr.next_chunk().unwrap() {
            assert!(bytes.len() <= MAX_SIZE);
            assert_eq!(c.len as usize, bytes.len());
            count += 1;
        }
        // The one buffer was never replaced or grown.
        assert_eq!(cr.buf.len(), 2 * MAX_SIZE);
        assert_eq!(cr.buf.as_ptr(), buf_ptr);
        assert!(count > len / MAX_SIZE as u64);
        assert_eq!(cr.finish().0, len);
    }

    #[test]
    fn read_errors_are_returned() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("disk on fire"))
            }
        }
        let mut cr = ChunkReader::new(Broken);
        assert!(cr.next().unwrap().is_err());
    }

    /// Random data, optionally squeezed to low entropy so that boundaries
    /// get rare and `MAX_SIZE` cuts happen too.
    fn input() -> impl Strategy<Value = Vec<u8>> {
        (
            any::<u64>(),
            0usize..400_000,
            prop_oneof![Just(0xffu8), Just(0x03), Just(0)],
        )
            .prop_map(|(seed, len, mask)| {
                random_bytes(len, seed)
                    .into_iter()
                    .map(|b| b & mask)
                    .collect()
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn chunks_concatenate_to_input(data in input()) {
            let (chunks, bytes) = stream(&data[..]);
            prop_assert_eq!(&bytes.concat(), &data);
            assert_well_formed(&chunks, &data);
            prop_assert_eq!(chunks, chunk_all(&data));
        }

        #[test]
        fn read_sizes_do_not_move_boundaries(
            data in input(),
            sizes in proptest::collection::vec(0usize..70_000, 1..8),
        ) {
            prop_assume!(sizes.iter().any(|&s| s > 0));
            let (trickled, _) = stream(Trickle { data: &data, sizes, k: 0 });
            prop_assert_eq!(trickled, chunk_all(&data));
        }
    }
}
