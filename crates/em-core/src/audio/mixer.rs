//! Mixes passthrough mic audio and translated audio into the virtual-mic output.

use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;

struct Buffers {
    passthrough: VecDeque<f32>,
    translation: VecDeque<f32>,
    /// Copy of the translated audio for the user's own headphones (FR-OUT-13).
    monitor: VecDeque<f32>,
    /// 0 = monitor off.
    monitor_gain: f32,
}

/// Shared between the audio threads and the session; cheap to clone.
#[derive(Clone)]
pub struct OutputMixer {
    inner: Arc<Mutex<Buffers>>,
    max_translation: usize,
    max_passthrough: usize,
}

fn push_capped(buf: &mut VecDeque<f32>, samples: &[f32], cap: usize) {
    buf.extend(samples.iter().copied());
    if buf.len() > cap {
        let excess = buf.len() - cap;
        buf.drain(..excess);
    }
}

impl OutputMixer {
    /// `max_buffer_samples` caps queued translation audio; passthrough keeps at most
    /// 100 ms at `device_hz` so the raw mic never lags.
    pub fn new(max_buffer_samples: usize, device_hz: u32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Buffers {
                passthrough: VecDeque::new(),
                translation: VecDeque::new(),
                monitor: VecDeque::new(),
                monitor_gain: 0.0,
            })),
            max_translation: max_buffer_samples,
            max_passthrough: (device_hz / 10) as usize,
        }
    }

    pub fn push_passthrough(&self, mono: &[f32]) {
        push_capped(&mut self.inner.lock().passthrough, mono, self.max_passthrough);
    }

    pub fn push_translation(&self, mono: &[f32]) {
        push_capped(&mut self.inner.lock().translation, mono, self.max_translation);
    }

    pub fn cancel_translation(&self) {
        let mut b = self.inner.lock();
        b.translation.clear();
        b.monitor.clear();
    }

    /// Volume of the headphone copy of translated audio, 0–1 (0 turns it off).
    pub fn set_monitor_gain(&self, gain: f32) {
        let mut b = self.inner.lock();
        b.monitor_gain = if gain.is_finite() { gain.clamp(0.0, 1.0) } else { 0.0 };
        if b.monitor_gain == 0.0 {
            b.monitor.clear();
        }
    }

    /// Fill the monitor device buffer (same rate as the virtual mic); silence when off.
    pub fn fill_monitor(&self, out: &mut [f32], channels: u16) {
        let ch = channels.max(1) as usize;
        let mut b = self.inner.lock();
        let g = b.monitor_gain;
        for frame in out.chunks_mut(ch) {
            frame.fill(b.monitor.pop_front().unwrap_or(0.0) * g);
        }
    }

    pub fn translation_pending(&self) -> usize {
        self.inner.lock().translation.len()
    }

    pub fn passthrough_pending(&self) -> usize {
        self.inner.lock().passthrough.len()
    }

    /// Fill an interleaved device buffer, writing the same mono sample to every channel.
    pub fn fill(&self, out: &mut [f32], channels: u16) {
        let ch = channels.max(1) as usize;
        let mut b = self.inner.lock();
        let monitor = b.monitor_gain > 0.0;
        for frame in out.chunks_mut(ch) {
            let p = b.passthrough.pop_front().unwrap_or(0.0);
            let t = b.translation.pop_front().unwrap_or(0.0);
            // Only what the meeting hears from translation, never the user's own mic.
            if monitor && t != 0.0 && b.monitor.len() < 48_000 * 10 {
                b.monitor.push_back(t);
            }
            let v = (p + t).clamp(-1.0, 1.0);
            frame.fill(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_copies_translation_only_when_on() {
        let m = OutputMixer::new(48_000, 48_000);
        m.push_passthrough(&[0.3, 0.3]);
        m.push_translation(&[0.5, 0.5]);
        let mut out = [0.0f32; 2];
        m.fill(&mut out, 1);
        let mut mon = [9.0f32; 2];
        m.fill_monitor(&mut mon, 1);
        assert_eq!(mon, [0.0, 0.0], "off by default");

        m.set_monitor_gain(0.5);
        m.push_passthrough(&[0.3, 0.3]);
        m.push_translation(&[0.4, 0.4]);
        m.fill(&mut out, 1);
        let mut mon = [0.0f32; 4];
        m.fill_monitor(&mut mon, 2);
        assert_eq!(mon, [0.2, 0.2, 0.2, 0.2], "translation at half volume, no mic");
        m.push_translation(&[0.4]);
        m.fill(&mut out[..1], 1);
        m.cancel_translation();
        m.fill_monitor(&mut mon, 1);
        assert_eq!(mon[0], 0.0, "cancel clears the monitor too");
    }

    #[test]
    fn fill_sums_and_clamps() {
        let m = OutputMixer::new(48_000, 48_000);
        m.push_passthrough(&[0.8, 0.1]);
        m.push_translation(&[0.5, 0.1]);
        let mut out = [0.0f32; 2];
        m.fill(&mut out, 1);
        assert_eq!(out[0], 1.0);
        assert!((out[1] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn fill_zero_when_empty() {
        let m = OutputMixer::new(48_000, 48_000);
        m.push_translation(&[0.3]);
        let mut out = [9.0f32; 3];
        m.fill(&mut out, 1);
        assert_eq!(out, [0.3, 0.0, 0.0]);
    }

    #[test]
    fn fill_duplicates_to_channels() {
        let m = OutputMixer::new(48_000, 48_000);
        m.push_translation(&[0.1, 0.2]);
        let mut out = [0.0f32; 4];
        m.fill(&mut out, 2);
        assert_eq!(out, [0.1, 0.1, 0.2, 0.2]);
    }

    #[test]
    fn cancel_clears_only_translation() {
        let m = OutputMixer::new(48_000, 48_000);
        m.push_passthrough(&[0.1; 10]);
        m.push_translation(&[0.2; 10]);
        m.cancel_translation();
        assert_eq!(m.translation_pending(), 0);
        assert_eq!(m.passthrough_pending(), 10);
    }

    #[test]
    fn passthrough_capped() {
        let m = OutputMixer::new(480_000, 48_000);
        m.push_passthrough(&vec![0.1; 48_000]);
        assert!(m.passthrough_pending() <= 4_800);
    }

    #[test]
    fn translation_capped() {
        let m = OutputMixer::new(100, 48_000);
        m.push_translation(&vec![0.1; 250]);
        assert_eq!(m.translation_pending(), 100);
    }
}
