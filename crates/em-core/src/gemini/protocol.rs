//! JSON messages for the Gemini Live Translate WebSocket.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::{json, Value};

pub const LIVE_MODEL: &str = "models/gemini-3.5-live-translate-preview";
pub const LIVE_ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    SetupComplete,
    InputTranscript { text: String, lang: Option<String> },
    OutputTranscript { text: String, lang: Option<String> },
    /// PCM16 mono 24 kHz.
    Audio(Vec<i16>),
    TurnComplete,
    ResumptionHandle(String),
    GoAway,
    /// Emitted by the session, never by the parser.
    Connection(ConnState),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConnState {
    Connecting,
    Connected,
    Reconnecting { attempt: u32 },
    Failed { reason: String, auth: bool },
}

/// Build the first frame of a session. `resume_handle = None` still enables resumption.
pub fn setup_message(target_lang: &str, echo_target: bool, resume_handle: Option<&str>) -> String {
    setup_message_opts(target_lang, echo_target, Some(resume_handle))
}

/// `resumption = None` omits the `sessionResumption` field entirely.
pub(crate) fn setup_message_opts(
    target_lang: &str,
    echo_target: bool,
    resumption: Option<Option<&str>>,
) -> String {
    let mut setup = json!({
        "model": LIVE_MODEL,
        "inputAudioTranscription": {},
        "outputAudioTranscription": {},
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "translationConfig": {
                "targetLanguageCode": target_lang,
                "echoTargetLanguage": echo_target,
            }
        }
    });
    if let Some(handle) = resumption {
        setup["sessionResumption"] = match handle {
            Some(h) => json!({ "handle": h }),
            None => json!({}),
        };
    }
    json!({ "setup": setup }).to_string()
}

/// Wrap 16 kHz PCM16 samples as a realtime input frame.
pub fn audio_message(pcm16_16k: &[i16]) -> String {
    let bytes: Vec<u8> = pcm16_16k.iter().flat_map(|s| s.to_le_bytes()).collect();
    json!({
        "realtimeInput": {
            "audio": { "data": B64.encode(bytes), "mimeType": "audio/pcm;rate=16000" }
        }
    })
    .to_string()
}

fn transcript(v: &Value) -> Option<(String, Option<String>)> {
    let text = v.get("text")?.as_str()?.to_string();
    if text.is_empty() {
        return None;
    }
    let lang = v.get("languageCode").and_then(Value::as_str).map(str::to_string);
    Some((text, lang))
}

/// Parse one server frame into zero or more events. Never panics.
pub fn parse_server_message(raw: &str) -> Vec<LiveEvent> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if v.get("setupComplete").is_some() {
        out.push(LiveEvent::SetupComplete);
    }
    if let Some(sc) = v.get("serverContent") {
        if let Some((text, lang)) = sc.get("inputTranscription").and_then(transcript) {
            out.push(LiveEvent::InputTranscript { text, lang });
        }
        if let Some((text, lang)) = sc.get("outputTranscription").and_then(transcript) {
            out.push(LiveEvent::OutputTranscript { text, lang });
        }
        if let Some(parts) = sc.pointer("/modelTurn/parts").and_then(Value::as_array) {
            for p in parts {
                if let Some(data) = p.pointer("/inlineData/data").and_then(Value::as_str) {
                    if let Ok(bytes) = B64.decode(data) {
                        let pcm = bytes
                            .chunks_exact(2)
                            .map(|b| i16::from_le_bytes([b[0], b[1]]))
                            .collect();
                        out.push(LiveEvent::Audio(pcm));
                    }
                }
            }
        }
        if sc.get("turnComplete").and_then(Value::as_bool) == Some(true) {
            out.push(LiveEvent::TurnComplete);
        }
    }
    if let Some(u) = v.get("sessionResumptionUpdate") {
        if u.get("resumable").and_then(Value::as_bool) == Some(true) {
            if let Some(h) = u.get("newHandle").and_then(Value::as_str) {
                out.push(LiveEvent::ResumptionHandle(h.to_string()));
            }
        }
    }
    if v.get("goAway").is_some() {
        out.push(LiveEvent::GoAway);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use serde_json::{json, Value};

    fn j(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn setup_contains_target_and_model() {
        let v = j(&setup_message("ja", false, None));
        assert_eq!(v["setup"]["model"], LIVE_MODEL);
        let tc = &v["setup"]["generationConfig"]["translationConfig"];
        assert_eq!(tc["targetLanguageCode"], "ja");
        assert_eq!(tc["echoTargetLanguage"], false);
        assert_eq!(v["setup"]["generationConfig"]["responseModalities"], json!(["AUDIO"]));
        assert_eq!(v["setup"]["sessionResumption"], json!({}));
        assert_eq!(v["setup"]["inputAudioTranscription"], json!({}));
        assert_eq!(v["setup"]["outputAudioTranscription"], json!({}));
    }

    #[test]
    fn setup_with_handle() {
        let v = j(&setup_message("en", true, Some("h1")));
        assert_eq!(v["setup"]["sessionResumption"]["handle"], "h1");
        assert_eq!(v["setup"]["generationConfig"]["translationConfig"]["echoTargetLanguage"], true);
    }

    #[test]
    fn audio_message_roundtrip() {
        let v = j(&audio_message(&[1, -2, 300]));
        let a = &v["realtimeInput"]["audio"];
        assert_eq!(a["mimeType"], "audio/pcm;rate=16000");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(a["data"].as_str().unwrap())
            .unwrap();
        assert_eq!(bytes, vec![1, 0, 254, 255, 44, 1]);
    }

    #[test]
    fn parse_transcripts() {
        assert_eq!(
            parse_server_message(r#"{"serverContent":{"inputTranscription":{"text":"Baik,","languageCode":"id"}}}"#),
            vec![LiveEvent::InputTranscript { text: "Baik,".into(), lang: Some("id".into()) }]
        );
        assert_eq!(
            parse_server_message(r#"{"serverContent":{"outputTranscription":{"text":"はい、"}}}"#),
            vec![LiveEvent::OutputTranscript { text: "はい、".into(), lang: None }]
        );
    }

    #[test]
    fn parse_audio() {
        let data = base64::engine::general_purpose::STANDARD.encode([0x01u8, 0x00, 0xFF, 0x7F]);
        let raw = format!(
            r#"{{"serverContent":{{"modelTurn":{{"parts":[{{"inlineData":{{"mimeType":"audio/pcm;rate=24000","data":"{data}"}}}}]}}}}}}"#
        );
        assert_eq!(parse_server_message(&raw), vec![LiveEvent::Audio(vec![1, 32767])]);
    }

    #[test]
    fn parse_misc() {
        assert_eq!(parse_server_message(r#"{"setupComplete":{}}"#), vec![LiveEvent::SetupComplete]);
        assert_eq!(
            parse_server_message(r#"{"serverContent":{"turnComplete":true}}"#),
            vec![LiveEvent::TurnComplete]
        );
        assert_eq!(
            parse_server_message(r#"{"sessionResumptionUpdate":{"newHandle":"h9","resumable":true}}"#),
            vec![LiveEvent::ResumptionHandle("h9".into())]
        );
        assert_eq!(
            parse_server_message(r#"{"sessionResumptionUpdate":{"newHandle":"h9","resumable":false}}"#),
            vec![]
        );
        assert_eq!(parse_server_message(r#"{"goAway":{"timeLeft":"10s"}}"#), vec![LiveEvent::GoAway]);
    }

    #[test]
    fn parse_ignores_noise() {
        for raw in [
            r#"{"serverContent":{}}"#,
            r#"{"serverContent":{},"usageMetadata":{"promptTokenCount":25}}"#,
            r#"{"serverContent":{"inputTranscription":{"languageCode":"id"}}}"#,
            "not json",
        ] {
            assert_eq!(parse_server_message(raw), vec![], "{raw}");
        }
    }
}
