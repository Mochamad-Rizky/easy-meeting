//! Streaming sample-rate conversion for mono f32 audio.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

/// Converts an arbitrary-length stream of mono samples between two rates.
/// Input is buffered internally until a full 10 ms block is available.
pub struct StreamResampler {
    inner: Option<Fft<f32>>,
    pending: Vec<f32>,
}

impl StreamResampler {
    pub fn new(from_hz: u32, to_hz: u32) -> anyhow::Result<Self> {
        let inner = if from_hz == to_hz {
            None
        } else {
            let chunk = (from_hz as usize / 100).max(1);
            Some(Fft::<f32>::new(
                from_hz as usize,
                to_hz as usize,
                chunk,
                1,
                FixedSync::Input,
            )?)
        };
        Ok(Self { inner, pending: Vec::new() })
    }

    /// Feed samples; returns whatever resampled output is ready.
    pub fn process(&mut self, mono: &[f32]) -> Vec<f32> {
        let Some(rs) = self.inner.as_mut() else {
            return mono.to_vec();
        };
        self.pending.extend_from_slice(mono);
        let mut out = Vec::new();
        loop {
            let need = rs.input_frames_next();
            if self.pending.len() < need {
                break;
            }
            let block = InterleavedSlice::new(&self.pending[..need], 1, need)
                .expect("block size matches");
            match rs.process(&block, None) {
                Ok(buf) => out.extend(buf.take_data()),
                Err(_) => break,
            }
            self.pending.drain(..need);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    fn run(from: u32, to: u32, piece: usize, input: &[f32]) -> Vec<f32> {
        let mut r = StreamResampler::new(from, to).unwrap();
        let mut out = Vec::new();
        for p in input.chunks(piece) {
            out.extend(r.process(p));
        }
        out
    }

    #[test]
    fn resample_48k_to_16k_length() {
        let mut input = sine(1000.0, 48_000, 1.0);
        input.extend(vec![0.0; 9_600]);
        let out = run(48_000, 16_000, 480, &input);
        // 1.2 s of input -> 19_200 samples; flushed portion keeps >= the 1 s of tone.
        assert!(out.len() >= 16_000 - 400 && out.len() <= 19_200 + 400, "{}", out.len());
    }

    #[test]
    fn resample_44k1_to_16k_length() {
        let mut input = sine(1000.0, 44_100, 1.0);
        input.extend(vec![0.0; 8_820]);
        let out = run(44_100, 16_000, 441, &input);
        assert!(out.len() >= 16_000 - 400 && out.len() <= 19_200 + 400, "{}", out.len());
    }

    #[test]
    fn resample_96k_to_16k_length() {
        let mut input = sine(1000.0, 96_000, 1.0);
        input.extend(vec![0.0; 19_200]);
        let out = run(96_000, 16_000, 960, &input);
        assert!(out.len() >= 16_000 - 400 && out.len() <= 19_200 + 400, "{}", out.len());
    }

    #[test]
    fn resample_24k_to_48k_length() {
        let input = sine(440.0, 24_000, 1.0);
        let out = run(24_000, 48_000, 480, &input);
        assert!((out.len() as i64 - 48_000).abs() <= 800, "{}", out.len());
    }

    #[test]
    fn resample_preserves_tone() {
        let input = sine(1000.0, 48_000, 1.2);
        let out = run(48_000, 16_000, 480, &input);
        // count zero crossings over the first second of steady output (skip filter warm-up)
        let seg = &out[400..16_400];
        let crossings = seg.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
        assert!((crossings as i64 - 2000).abs() <= 40, "{crossings}");
    }

    #[test]
    fn resample_identity() {
        let mut r = StreamResampler::new(16_000, 16_000).unwrap();
        assert_eq!(r.process(&[0.1, 0.2, 0.3]), vec![0.1, 0.2, 0.3]);
    }
}
