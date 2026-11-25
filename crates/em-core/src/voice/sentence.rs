//! Groups streaming translated text into whole sentences for TTS.

use std::time::{Duration, Instant};

/// Unpunctuated text is spoken after this much silence from the translator.
pub const SENTENCE_IDLE_FLUSH: Duration = Duration::from_millis(600);
/// Very short leftovers wait longer, so more text can join them.
pub const SHORT_IDLE_FLUSH: Duration = Duration::from_millis(2000);

#[derive(Default)]
pub struct SentenceBuffer {
    pending: String,
    last_push: Option<Instant>,
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0xAC00..=0xD7AF)
}

/// Too short to speak on its own: < 4 CJK characters, or < 3 words otherwise.
fn is_short(text: &str) -> bool {
    let cjk = text.chars().filter(|&c| is_cjk(c)).count();
    if cjk > 0 {
        cjk < 4
    } else {
        text.split_whitespace().count() < 3
    }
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
                let ends = is_hard_stop(c)
                    || (c == '.' && matches!(next, Some(n) if n.is_whitespace()));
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
        let more = t + Duration::from_millis(900);
        assert_eq!(b.push("の朝、お送りします。", more), vec!["明日の朝、お送りします。"]);
    }

    #[test]
    fn idle_tick_flushes() {
        let mut b = SentenceBuffer::new();
        let t = Instant::now();
        b.push("明日の朝", t);
        assert_eq!(b.tick(t + Duration::from_millis(599)), None);
        assert_eq!(b.tick(t + SENTENCE_IDLE_FLUSH).as_deref(), Some("明日の朝"));
        assert_eq!(b.tick(t + Duration::from_secs(5)), None);
    }
}
