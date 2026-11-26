//! JSON-line protocol shared with the Swift helper (apple-helper/Sources/HelperCore).

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum HelperCommand {
    StartSpeech {
        locale: String,
        silence_ms: u32,
        soft_after_ms: u32,
        soft_silence_ms: u32,
        max_segment_ms: u32,
    },
    /// Base64 PCM16 LE mono 16 kHz.
    Audio {
        pcm: String,
    },
    StopSpeech,
    Translate {
        id: u64,
        text: String,
        source: String,
        target: String,
    },
    Speak {
        id: u64,
        text: String,
        lang: String,
    },
    CancelSpeak,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum HelperEvent {
    Ready,
    Partial {
        text: String,
    },
    Final {
        text: String,
    },
    Translation {
        id: u64,
        text: String,
    },
    /// Base64 PCM16 LE mono at `rate` Hz.
    SpeechAudio {
        id: u64,
        pcm: String,
        rate: u32,
    },
    SpeechDone {
        id: u64,
    },
    Error {
        #[serde(default)]
        id: Option<u64>,
        message: String,
    },
}

/// How eagerly speech is cut into pieces to translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    /// Translate phrase by phrase while the user keeps talking (cuts at commas).
    #[default]
    Live,
    /// Wait for a clear pause; whole sentences translate more naturally.
    Sentence,
}

/// Mirrors `SegmentConfig.phrase` / `.sentence` in the Swift helper.
pub fn start_speech(locale: &str, pace: Pace) -> HelperCommand {
    let (silence_ms, soft_after_ms, soft_silence_ms, max_segment_ms) = match pace {
        Pace::Live => (180, 4_000, 120, 10_000),
        Pace::Sentence => (600, 10_000, 180, 15_000),
    };
    HelperCommand::StartSpeech { locale: locale.into(), silence_ms, soft_after_ms, soft_silence_ms, max_segment_ms }
}

pub fn audio_command(samples: &[i16]) -> HelperCommand {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    HelperCommand::Audio { pcm: B64.encode(bytes) }
}

/// Decode base64 PCM16; invalid input yields no samples.
pub fn decode_pcm(b64: &str) -> Vec<i16> {
    match B64.decode(b64) {
        Ok(b) if b.len() % 2 == 0 => b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_match_swift_names() {
        let j = |c: &HelperCommand| serde_json::to_string(c).unwrap();
        assert_eq!(
            j(&start_speech("id-ID", Pace::Live)),
            r#"{"cmd":"start_speech","locale":"id-ID","silence_ms":180,"soft_after_ms":4000,"soft_silence_ms":120,"max_segment_ms":10000}"#
        );
        assert_eq!(
            j(&start_speech("en-US", Pace::Sentence)),
            r#"{"cmd":"start_speech","locale":"en-US","silence_ms":600,"soft_after_ms":10000,"soft_silence_ms":180,"max_segment_ms":15000}"#
        );
        assert_eq!(j(&HelperCommand::StopSpeech), r#"{"cmd":"stop_speech"}"#);
        assert_eq!(
            j(&HelperCommand::Translate { id: 7, text: "halo".into(), source: "id".into(), target: "ja".into() }),
            r#"{"cmd":"translate","id":7,"text":"halo","source":"id","target":"ja"}"#
        );
        assert_eq!(
            j(&HelperCommand::Speak { id: 3, text: "はい".into(), lang: "ja".into() }),
            r#"{"cmd":"speak","id":3,"text":"はい","lang":"ja"}"#
        );
        assert_eq!(j(&HelperCommand::CancelSpeak), r#"{"cmd":"cancel_speak"}"#);
        assert_eq!(j(&audio_command(&[1, -2])), r#"{"cmd":"audio","pcm":"AQD+/w=="}"#);
    }

    #[test]
    fn pace_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Pace::Live).unwrap(), "\"live\"");
        assert_eq!(serde_json::from_str::<Pace>("\"sentence\"").unwrap(), Pace::Sentence);
    }

    #[test]
    fn parses_swift_events() {
        let p = |s: &str| serde_json::from_str::<HelperEvent>(s).unwrap();
        assert_eq!(p(r#"{"event":"ready"}"#), HelperEvent::Ready);
        assert_eq!(p(r#"{"event":"final","text":"Baik"}"#), HelperEvent::Final { text: "Baik".into() });
        assert_eq!(p(r#"{"event":"partial","text":"Ba"}"#), HelperEvent::Partial { text: "Ba".into() });
        assert_eq!(
            p(r#"{"event":"translation","id":7,"text":"はい"}"#),
            HelperEvent::Translation { id: 7, text: "はい".into() }
        );
        assert_eq!(p(r#"{"event":"speech_done","id":3}"#), HelperEvent::SpeechDone { id: 3 });
        assert_eq!(p(r#"{"event":"error","message":"x"}"#), HelperEvent::Error { id: None, message: "x".into() });
        assert_eq!(
            p(r#"{"event":"error","id":2,"message":"x"}"#),
            HelperEvent::Error { id: Some(2), message: "x".into() }
        );
        match p(r#"{"event":"speech_audio","id":3,"pcm":"AQD+/w==","rate":22050}"#) {
            HelperEvent::SpeechAudio { id, pcm, rate } => {
                assert_eq!((id, rate), (3, 22050));
                assert_eq!(decode_pcm(&pcm), vec![1, -2]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn decode_pcm_tolerates_garbage() {
        assert_eq!(decode_pcm("not base64!"), Vec::<i16>::new());
        assert_eq!(decode_pcm("AQ=="), Vec::<i16>::new()); // odd byte count
    }
}
