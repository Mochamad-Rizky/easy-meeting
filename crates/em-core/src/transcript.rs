//! Assembles streaming transcript fragments into overlay lines.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

pub use crate::gemini::LiveEvent;

/// Process-wide so a restarted session never reuses ids the UI already holds.
static NEXT_LINE_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_LINE_ID.fetch_add(1, Ordering::Relaxed)
}

pub const LINE_IDLE_CLOSE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Me,
    Them,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptLine {
    pub id: u64,
    pub direction: Direction,
    pub original: String,
    pub translated: String,
    pub is_final: bool,
}

pub struct TranscriptBuilder {
    line: TranscriptLine,
    last_fragment: Option<Instant>,
}

impl TranscriptBuilder {
    pub fn new(direction: Direction) -> Self {
        Self {
            line: TranscriptLine { id: next_id(), direction, original: String::new(), translated: String::new(), is_final: false },
            last_fragment: None,
        }
    }

    pub fn on_event(&mut self, ev: &LiveEvent, now: Instant) -> Option<TranscriptLine> {
        match ev {
            LiveEvent::InputTranscript { text, .. } => {
                self.line.original.push_str(text);
                self.last_fragment = Some(now);
                Some(self.line.clone())
            }
            LiveEvent::OutputTranscript { text, .. } => {
                self.line.translated.push_str(text);
                self.last_fragment = Some(now);
                Some(self.line.clone())
            }
            LiveEvent::TurnComplete => self.close(),
            _ => None,
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<TranscriptLine> {
        match self.last_fragment {
            Some(t) if now.duration_since(t) >= LINE_IDLE_CLOSE => self.close(),
            _ => None,
        }
    }

    fn close(&mut self) -> Option<TranscriptLine> {
        self.last_fragment = None;
        if self.line.original.is_empty() && self.line.translated.is_empty() {
            return None;
        }
        let mut done = self.line.clone();
        done.is_final = true;
        self.line.id = next_id();
        self.line.original.clear();
        self.line.translated.clear();
        Some(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn inp(t: &str) -> LiveEvent {
        LiveEvent::InputTranscript { text: t.into(), lang: Some("id".into()) }
    }
    fn outp(t: &str) -> LiveEvent {
        LiveEvent::OutputTranscript { text: t.into(), lang: Some("ja".into()) }
    }

    #[test]
    fn appends_fragments() {
        let mut b = TranscriptBuilder::new(Direction::Me);
        let t = Instant::now();
        b.on_event(&inp("Baik, terima kasih atas"), t);
        let l = b.on_event(&inp(" waktunya."), t).unwrap();
        assert_eq!(l.original, "Baik, terima kasih atas waktunya.");
        b.on_event(&outp("はい、"), t);
        let l = b.on_event(&outp("お時間をありがとう"), t).unwrap();
        assert_eq!(l.translated, "はい、お時間をありがとう");
        assert!(!l.is_final);
        assert_eq!(l.direction, Direction::Me);
    }

    #[test]
    fn turn_complete_finalizes_and_new_id() {
        let mut b = TranscriptBuilder::new(Direction::Me);
        let t = Instant::now();
        let first = b.on_event(&inp("a"), t).unwrap();
        let done = b.on_event(&LiveEvent::TurnComplete, t).unwrap();
        assert!(done.is_final);
        assert_eq!(done.id, first.id);
        let next = b.on_event(&inp("b"), t).unwrap();
        assert!(next.id > first.id);
        assert_eq!(next.original, "b");
    }

    #[test]
    fn idle_tick_finalizes() {
        let mut b = TranscriptBuilder::new(Direction::Them);
        let t = Instant::now();
        b.on_event(&outp("x"), t);
        assert_eq!(b.tick(t + Duration::from_millis(1499)), None);
        let l = b.tick(t + LINE_IDLE_CLOSE).unwrap();
        assert!(l.is_final);
        assert_eq!(b.tick(t + Duration::from_secs(5)), None);
    }

    #[test]
    fn empty_close_is_none() {
        let mut b = TranscriptBuilder::new(Direction::Me);
        assert_eq!(b.on_event(&LiveEvent::TurnComplete, Instant::now()), None);
        assert_eq!(b.on_event(&LiveEvent::SetupComplete, Instant::now()), None);
    }

    #[test]
    fn ids_unique_across_builders() {
        let t = Instant::now();
        let a = TranscriptBuilder::new(Direction::Me).on_event(&inp("a"), t).unwrap();
        let b = TranscriptBuilder::new(Direction::Me).on_event(&inp("b"), t).unwrap();
        assert_ne!(a.id, b.id, "a restarted session must not reuse line ids");
    }

    #[test]
    fn serializes_camel_case() {
        let mut b = TranscriptBuilder::new(Direction::Me);
        let l = b.on_event(&inp("a"), Instant::now()).unwrap();
        let v = serde_json::to_value(&l).unwrap();
        assert_eq!(v["isFinal"], false);
        assert_eq!(v["direction"], "me");
    }
}
