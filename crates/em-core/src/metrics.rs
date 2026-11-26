//! Latency measurements per utterance (FR-MET): shown in the UI, summarized in the log.

use std::collections::BTreeMap;

use serde::Serialize;

/// Pipeline spans measured for each utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Span {
    /// Final dictation text → translation received.
    Translate,
    /// Final dictation text → first translated audio sent to the virtual mic.
    FinalToAudio,
}

#[derive(Debug, Default, Clone)]
pub struct Latency {
    samples: BTreeMap<Span, Vec<u32>>,
}

/// What the UI shows: the last utterance and the session median, in milliseconds.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencySummary {
    pub last_ms: Option<u32>,
    pub median_ms: Option<u32>,
}

fn percentile(sorted: &[u32], p: f64) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted.get(idx).copied()
}

impl Latency {
    pub fn record(&mut self, span: Span, ms: u32) {
        let v = self.samples.entry(span).or_default();
        v.push(ms);
        // Bounded memory for very long sessions.
        if v.len() > 5000 {
            v.remove(0);
        }
    }

    pub fn summary(&self, span: Span) -> LatencySummary {
        let Some(v) = self.samples.get(&span) else { return LatencySummary::default() };
        let mut sorted = v.clone();
        sorted.sort_unstable();
        LatencySummary { last_ms: v.last().copied(), median_ms: percentile(&sorted, 0.5) }
    }

    /// One log line per span: count, p50 and p95. No speech text.
    pub fn report(&self) -> String {
        self.samples
            .iter()
            .map(|(span, v)| {
                let mut s = v.clone();
                s.sort_unstable();
                format!(
                    "{span:?}: n={} p50={}ms p95={}ms",
                    s.len(),
                    percentile(&s, 0.5).unwrap_or(0),
                    percentile(&s, 0.95).unwrap_or(0)
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_has_last_and_median() {
        let mut l = Latency::default();
        assert_eq!(l.summary(Span::FinalToAudio), LatencySummary::default());
        for ms in [900, 700, 1200, 800] {
            l.record(Span::FinalToAudio, ms);
        }
        let s = l.summary(Span::FinalToAudio);
        assert_eq!(s.last_ms, Some(800));
        assert_eq!(s.median_ms, Some(900));
    }

    #[test]
    fn report_lists_p50_and_p95() {
        let mut l = Latency::default();
        for ms in 1..=100 {
            l.record(Span::Translate, ms * 10);
        }
        assert_eq!(l.report(), "Translate: n=100 p50=510ms p95=950ms");
    }
}
