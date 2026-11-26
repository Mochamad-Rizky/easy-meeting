//! Transcript lines shown in the overlay and panel.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

/// Process-wide so a restarted session never reuses ids the UI already holds.
static NEXT_LINE_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_line_id() -> u64 {
    NEXT_LINE_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Me,
    Them,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStatus {
    /// Still being spoken: dictation text may change.
    Partial,
    /// Final text, translation pending.
    Translating,
    Done,
    /// Translation failed; `translated` is empty.
    Failed,
    /// Translated, but its speech was cancelled (⌃⌥X, mute, mode change).
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptLine {
    pub id: u64,
    pub direction: Direction,
    pub original: String,
    pub translated: String,
    pub status: LineStatus,
    /// Unix time in milliseconds when the utterance was first seen.
    pub at_ms: u64,
}

impl TranscriptLine {
    pub fn new(id: u64, direction: Direction, original: String, at_ms: u64) -> Self {
        Self { id, direction, original, translated: String::new(), status: LineStatus::Partial, at_ms }
    }

    pub fn with(mut self, status: LineStatus, translated: impl Into<String>) -> Self {
        self.status = status;
        self.translated = translated.into();
        self
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_increasing() {
        let a = next_line_id();
        let b = next_line_id();
        assert!(b > a);
    }

    #[test]
    fn serializes_camel_case() {
        let l = TranscriptLine::new(1, Direction::Me, "a".into(), 42).with(LineStatus::Cancelled, "b");
        let v = serde_json::to_value(&l).unwrap();
        assert_eq!(v["status"], "cancelled");
        assert_eq!(v["atMs"], 42);
        assert_eq!(v["translated"], "b");
        assert_eq!(v["direction"], "me");
    }
}
