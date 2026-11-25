//! Groups streaming translated text into whole sentences for TTS.

use std::time::{Duration, Instant};

/// Unpunctuated text is spoken after this much silence from the translator.
/// Gemini Live Translate emits a fragment roughly every second (max gap seen
/// 1.23 s), so anything shorter cuts phrases mid-word.
pub const SENTENCE_IDLE_FLUSH: Duration = Duration::from_millis(1500);
/// Very short leftovers wait longer, so more text can join them.
pub const SHORT_IDLE_FLUSH: Duration = Duration::from_millis(2500);

#[derive(Default)]
pub struct SentenceBuffer {
    pending: String,
    last_push: Option<Instant>,
}

/// CJK letters (kana, ideographs, hangul, full-width alphanumerics), not punctuation.
fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x9FFF | 0xF900..=0xFAFF | 0xFF10..=0xFF5A | 0xAC00..=0xD7AF)
}

/// Size of a piece of text: CJK letters if it has any, else words.
fn size(text: &str) -> (usize, usize) {
    let cjk = text.chars().filter(|&c| is_cjk(c)).count();
    (cjk, text.split_whitespace().count())
}

/// Too short to speak on its own: < 4 CJK letters, or < 3 words otherwise.
fn is_short(text: &str) -> bool {
    match size(text) {
        (cjk, _) if cjk > 0 => cjk < 4,
        (_, words) => words < 3,
    }
}

/// A clause long enough to speak at a comma: ≥ 5 CJK letters or ≥ 5 words.
fn is_speakable_clause(text: &str) -> bool {
    match size(text) {
        (cjk, _) if cjk > 0 => cjk >= 5,
        (_, words) => words >= 5,
    }
}

fn is_soft_stop(c: char) -> bool {
    matches!(c, '、' | '，' | ',')
}

fn is_hard_stop(c: char) -> bool {
    matches!(c, '。' | '．' | '！' | '？' | '!' | '?')
}

impl SentenceBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a fragment; returns every sentence it completed.
    pub fn push(&mut self, fragment: &str, now: Instant) -> Vec<String> {
        self.pending.push_str(fragment);
        self.last_push = Some(now);
        let mut out = Vec::new();
        loop {
            let chars: Vec<(usize, char)> = self.pending.char_indices().collect();
            let mut cut = None;
            for (i, &(pos, c)) in chars.iter().enumerate() {
                let next = chars.get(i + 1).map(|&(_, n)| n);
                let followed_by_space = matches!(next, Some(n) if n.is_whitespace());
                let ends = is_hard_stop(c)
                    || (c == '.' && followed_by_space)
                    // Speak long clauses at a comma instead of waiting for the full
                    // sentence (measured: up to 5 s less delay). ASCII commas need a
                    // following space so "1,000" is not split.
                    || (is_soft_stop(c)
                        && (c != ',' || followed_by_space)
                        && is_speakable_clause(&self.pending[..pos]));
                if ends {
                    cut = Some(pos + c.len_utf8());
                    break;
                }
            }
            let Some(cut) = cut else { break };
            let sentence = self.pending[..cut].trim().to_string();
            self.pending.drain(..cut);
            if !sentence.is_empty() {
                out.push(sentence);
            }
        }
        out
    }

    /// Emit whatever is pending (e.g. on turnComplete).
    pub fn flush(&mut self) -> Option<String> {
        self.last_push = None;
        let s = self.pending.trim().to_string();
        self.pending.clear();
        (!s.is_empty()).then_some(s)
    }

    /// Flush pending text once the translator has been quiet long enough.
    pub fn tick(&mut self, now: Instant) -> Option<String> {
        let wait = if is_short(self.pending.trim()) { SHORT_IDLE_FLUSH } else { SENTENCE_IDLE_FLUSH };
        match self.last_push {
            Some(t) if now.duration_since(t) >= wait => self.flush(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn splits_japanese() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("はい、お時間を", t).is_empty());
        assert_eq!(b.push("ありがとうございます。書類を", t), vec!["はい、お時間をありがとうございます。"]);
        assert_eq!(b.push("お送りします！明日", t), vec!["書類をお送りします！"]);
        assert_eq!(b.flush().as_deref(), Some("明日"));
        assert_eq!(b.flush(), None);
    }

    #[test]
    fn splits_english_not_decimals() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("Version 3.5 is", t).is_empty());
        assert_eq!(b.push(" ready. Is it ok?", t), vec!["Version 3.5 is ready.", "Is it ok?"]);
        assert_eq!(b.flush(), None);
    }

    #[test]
    fn keeps_partial_until_flush() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("The end is near", t).is_empty());
        assert_eq!(b.flush().as_deref(), Some("The end is near"));
    }

    #[test]
    fn short_fragment_waits_longer_before_idle_flush() {
        // A 2-char fragment ("明日") made the TTS model ramble; give the
        // translator time to finish the phrase first.
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        b.push("明日", t);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH), None);
        assert_eq!(b.tick(t + SHORT_IDLE_FLUSH).as_deref(), Some("明日"));
        b.push("OK", t);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH), None);
    }

    #[test]
    fn short_fragment_joins_following_text() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        b.push("明日", t);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH), None);
        let more = t + Duration::from_millis(1200);
        assert_eq!(b.push("の朝、お送りします。", more), vec!["明日の朝、お送りします。"]);
    }

    #[test]
    fn long_clause_spoken_at_comma() {
        // Measured: waiting for 。 delayed this sentence by 5 s.
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("明日", t).is_empty());
        assert_eq!(b.push("の朝に、", t), vec!["明日の朝に、"]);
        assert!(b.push("それから実現の", t).is_empty());
    }

    #[test]
    fn short_clause_waits_for_more() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("今日は、", t).is_empty(), "3-char clause is too short to speak alone");
        assert_eq!(b.push("提案書を送ります。", t), vec!["今日は、提案書を送ります。"]);
    }

    #[test]
    fn english_clause_split_on_comma() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        assert!(b.push("Yes, ", t).is_empty());
        assert_eq!(
            b.push("I will send the proposal tomorrow morning, and then", t),
            vec!["Yes, I will send the proposal tomorrow morning,"]
        );
    }

    /// Real Gemini Live Translate output (id→ja, 2026-11-26): fragments ~1 s apart.
    #[test]
    fn measured_gemini_stream_is_not_cut_mid_phrase() {
        let frags: [(u64, &str); 12] = [
            (3020, "はい、"), (3740, "ありがとうござい"), (4720, "ます。今日"), (5740, "は、"),
            (6970, "提案書を"), (7990, "チームに送ります。"), (8970, "明日"), (10000, "の朝に、"),
            (10970, "それから"), (11980, "実現のスケジュール"), (12970, "について話し"), (13970, "合いましょう。"),
        ];
        let t0 = Instant::now();
        let mut b = SentenceBuffer::new();
        let mut spoken: Vec<(u64, String)> = Vec::new();
        let mut next = 0;
        for ms in (0..16_000u64).step_by(250) {
            while next < frags.len() && frags[next].0 <= ms {
                let at = t0 + Duration::from_millis(frags[next].0);
                spoken.extend(b.push(frags[next].1, at).into_iter().map(|s| (frags[next].0, s)));
                next += 1;
            }
            if let Some(s) = b.tick(t0 + Duration::from_millis(ms)) {
                spoken.push((ms, s));
            }
        }
        let texts: Vec<&str> = spoken.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "はい、ありがとうございます。",
                "今日は、提案書をチームに送ります。",
                "明日の朝に、",
                "それから実現のスケジュールについて話し合いましょう。",
            ],
            "{spoken:?}"
        );
        assert_eq!(spoken[2].0, 10_000, "clause spoken as soon as its comma arrives");
    }

    #[test]
    fn idle_tick_flushes() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        b.push("明日の朝", t);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH - Duration::from_millis(1)), None);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH).as_deref(), Some("明日の朝"));
        assert_eq!(b.tick(t + Duration::from_secs(5)), None);
    }
}
