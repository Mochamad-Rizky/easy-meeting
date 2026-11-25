//! After a cancel, drops the rest of the translated utterance that is still streaming in.

use std::time::{Duration, Instant};

use parking_lot::Mutex;

pub use crate::gemini::LiveEvent;

/// A pause this long in incoming audio means the cancelled utterance has ended.
pub const CANCEL_GAP: Duration = Duration::from_millis(800);

#[derive(Default)]
pub struct PlaybackGate {
    /// `Some(last_seen)` while discarding; `last_seen` = cancel time or last dropped audio.
    discarding: Mutex<Option<Instant>>,
}

impl PlaybackGate {
    pub fn cancel(&self, now: Instant) {
        *self.discarding.lock() = Some(now);
    }

    /// True while the rest of a cancelled utterance is still being dropped.
    pub fn discarding(&self, now: Instant) -> bool {
        matches!(*self.discarding.lock(), Some(last) if now.duration_since(last) < CANCEL_GAP)
    }

    /// Returns false for audio that belongs to a cancelled utterance.
    pub fn admit(&self, ev: &LiveEvent, now: Instant) -> bool {
        let mut d = self.discarding.lock();
        match ev {
            LiveEvent::TurnComplete => {
                *d = None;
                true
            }
            LiveEvent::Audio(_) => match *d {
                Some(last) if now.duration_since(last) < CANCEL_GAP => {
                    *d = Some(now);
                    false
                }
                Some(_) => {
                    *d = None;
                    true
                }
                None => true,
            },
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn audio() -> LiveEvent {
        LiveEvent::Audio(vec![1, 2, 3])
    }

    #[test]
    fn admits_audio_normally() {
        let g = PlaybackGate::default();
        assert!(g.admit(&audio(), Instant::now()));
    }

    #[test]
    fn cancel_drops_rest_of_turn_until_turn_complete() {
        let g = PlaybackGate::default();
        let t = Instant::now();
        g.cancel(t);
        assert!(!g.admit(&audio(), t + Duration::from_millis(100)));
        assert!(!g.admit(&audio(), t + Duration::from_millis(400)));
        g.admit(&LiveEvent::TurnComplete, t + Duration::from_millis(500));
        assert!(g.admit(&audio(), t + Duration::from_millis(600)));
    }

    #[test]
    fn cancel_ends_after_audio_gap() {
        let g = PlaybackGate::default();
        let t = Instant::now();
        g.cancel(t);
        assert!(!g.admit(&audio(), t + Duration::from_millis(300)));
        // a new utterance starts after a pause in the audio stream
        assert!(g.admit(&audio(), t + Duration::from_millis(300) + CANCEL_GAP));
    }

    #[test]
    fn reports_discarding_state() {
        let g = PlaybackGate::default();
        let t = Instant::now();
        assert!(!g.discarding(t));
        g.cancel(t);
        assert!(g.discarding(t + Duration::from_millis(100)));
        assert!(!g.discarding(t + CANCEL_GAP));
        g.cancel(t);
        g.admit(&LiveEvent::TurnComplete, t);
        assert!(!g.discarding(t));
    }

    #[test]
    fn non_audio_events_always_pass() {
        let g = PlaybackGate::default();
        g.cancel(Instant::now());
        let ev = LiveEvent::OutputTranscript { text: "x".into(), lang: None };
        assert!(g.admit(&ev, Instant::now()));
    }
}
