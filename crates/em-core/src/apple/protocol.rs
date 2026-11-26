//! JSON-line protocol shared with the Swift helper (apple-helper/Sources/HelperCore).

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};

/// Protocol version this app speaks; the helper reports its own in `ready`.
pub const PROTOCOL_VERSION: u32 = 2;

/// Whose speech a dictation stream carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stream {
    /// The user's microphone.
    #[default]
    Me,
    /// The meeting app, through the process tap.
    Them,
}

/// A process playing audio, as seen by Core Audio.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AudioApp {
    pub pid: i32,
    pub bundle_id: String,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum HelperCommand {
    StartSpeech {
        stream: Stream,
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
    StopSpeech {
        stream: Stream,
    },
    /// Finalize what was said so far now (push-to-talk released).
    FlushSpeech {
        stream: Stream,
    },
    /// Tap what these apps play (bundle-id prefix or exact pid) into the `them` stream.
    StartTap {
        bundle_ids: Vec<String>,
        pids: Vec<i32>,
    },
    StopTap,
    ListAudioApps,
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
    Ready {
        /// Missing in helpers older than version 2.
        #[serde(default)]
        protocol: u32,
    },
    SpeechReady {
        stream: Stream,
        locale: String,
    },
    SpeechDownload {
        stream: Stream,
        locale: String,
        percent: u8,
    },
    Partial {
        #[serde(default)]
        stream: Stream,
        text: String,
    },
    Final {
        #[serde(default)]
        stream: Stream,
        text: String,
    },
    TapStarted {
        apps: Vec<String>,
    },
    TapStopped,
    TapFailed {
        message: String,
    },
    AudioApps {
        apps: Vec<AudioApp>,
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
pub fn start_speech(stream: Stream, locale: &str, pace: Pace) -> HelperCommand {
    let (silence_ms, soft_after_ms, soft_silence_ms, max_segment_ms) = match pace {
        Pace::Live => (180, 4_000, 120, 10_000),
        Pace::Sentence => (600, 10_000, 180, 15_000),
    };
    HelperCommand::StartSpeech {
        stream,
        locale: locale.into(),
        silence_ms,
        soft_after_ms,
        soft_silence_ms,
        max_segment_ms,
    }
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
            j(&start_speech(Stream::Me, "id-ID", Pace::Live)),
            r#"{"cmd":"start_speech","stream":"me","locale":"id-ID","silence_ms":180,"soft_after_ms":4000,"soft_silence_ms":120,"max_segment_ms":10000}"#
        );
        assert_eq!(
            j(&start_speech(Stream::Them, "en-US", Pace::Sentence)),
            r#"{"cmd":"start_speech","stream":"them","locale":"en-US","silence_ms":600,"soft_after_ms":10000,"soft_silence_ms":180,"max_segment_ms":15000}"#
        );
        assert_eq!(j(&HelperCommand::StopSpeech { stream: Stream::Them }), r#"{"cmd":"stop_speech","stream":"them"}"#);
        assert_eq!(
            j(&HelperCommand::StartTap { bundle_ids: vec!["us.zoom.xos".into()], pids: vec![] }),
            r#"{"cmd":"start_tap","bundle_ids":["us.zoom.xos"],"pids":[]}"#
        );
        assert_eq!(j(&HelperCommand::StopTap), r#"{"cmd":"stop_tap"}"#);
        assert_eq!(j(&HelperCommand::FlushSpeech { stream: Stream::Me }), r#"{"cmd":"flush_speech","stream":"me"}"#);
        assert_eq!(j(&HelperCommand::ListAudioApps), r#"{"cmd":"list_audio_apps"}"#);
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
        assert_eq!(p(r#"{"event":"ready"}"#), HelperEvent::Ready { protocol: 0 });
        assert_eq!(p(r#"{"event":"ready","protocol":2}"#), HelperEvent::Ready { protocol: 2 });
        assert_eq!(
            p(r#"{"event":"final","text":"Baik"}"#),
            HelperEvent::Final { stream: Stream::Me, text: "Baik".into() }
        );
        assert_eq!(
            p(r#"{"event":"partial","stream":"them","text":"は"}"#),
            HelperEvent::Partial { stream: Stream::Them, text: "は".into() }
        );
        assert_eq!(
            p(r#"{"event":"speech_ready","stream":"them","locale":"ja-JP"}"#),
            HelperEvent::SpeechReady { stream: Stream::Them, locale: "ja-JP".into() }
        );
        assert_eq!(
            p(r#"{"event":"tap_started","apps":["us.zoom.xos"]}"#),
            HelperEvent::TapStarted { apps: vec!["us.zoom.xos".into()] }
        );
        assert_eq!(p(r#"{"event":"tap_failed","message":"no"}"#), HelperEvent::TapFailed { message: "no".into() });
        assert_eq!(
            p(r#"{"event":"speech_download","stream":"them","locale":"ja-JP","percent":40}"#),
            HelperEvent::SpeechDownload { stream: Stream::Them, locale: "ja-JP".into(), percent: 40 }
        );
        assert_eq!(
            p(r#"{"event":"audio_apps","apps":[{"bundle_id":"us.zoom.xos","pid":7,"playing":true}]}"#),
            HelperEvent::AudioApps { apps: vec![AudioApp { pid: 7, bundle_id: "us.zoom.xos".into(), playing: true }] }
        );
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
