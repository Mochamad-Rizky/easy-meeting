//! Splits a stream of samples into fixed-size chunks.

use std::collections::VecDeque;

pub struct Chunker {
    chunk_len: usize,
    buf: VecDeque<i16>,
}

impl Chunker {
    pub fn new(chunk_len: usize) -> Self {
        Self { chunk_len, buf: VecDeque::new() }
    }

    pub fn push(&mut self, samples: &[i16]) {
        self.buf.extend(samples.iter().copied());
    }

    /// Returns exactly `chunk_len` samples once enough have been pushed.
    pub fn pop_chunk(&mut self) -> Option<Vec<i16>> {
        if self.buf.len() < self.chunk_len {
            return None;
        }
        Some(self.buf.drain(..self.chunk_len).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunker_emits_exact_chunks() {
        let mut c = Chunker::new(1600);
        c.push(&vec![1i16; 4000]);
        assert_eq!(c.pop_chunk().map(|v| v.len()), Some(1600));
        assert_eq!(c.pop_chunk().map(|v| v.len()), Some(1600));
        assert_eq!(c.pop_chunk(), None);
        c.push(&[]);
        assert_eq!(c.pop_chunk(), None);
        c.push(&vec![2i16; 800]);
        let chunk = c.pop_chunk().unwrap();
        assert_eq!(chunk.len(), 1600);
        assert_eq!(chunk[0], 1);
        assert_eq!(chunk[1599], 2);
    }
}
