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

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptLine {
    pub id: u64,
    pub direction: Direction,
    pub original: String,
    pub translated: String,
    pub is_final: bool,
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
        let l = TranscriptLine {
            id: 1,
            direction: Direction::Me,
            original: "a".into(),
            translated: "b".into(),
            is_final: false,
        };
        let v = serde_json::to_value(&l).unwrap();
        assert_eq!(v["isFinal"], false);
        assert_eq!(v["direction"], "me");
    }
}
