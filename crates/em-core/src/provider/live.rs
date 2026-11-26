//! Gemini Live speech-to-speech translation (S2S stage): protocol and a long-lived
//! WebSocket session with reconnect and session resumption.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

pub const DEFAULT_LIVE_MODEL: &str = "gemini-3.5-live-translate-preview";
pub const LIVE_ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    SetupComplete,
    InputTranscript {
        text: String,
        lang: Option<String>,
    },
    OutputTranscript {
        text: String,
        lang: Option<String>,
    },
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
pub fn setup_message(model: &str, target_lang: &str, echo_target: bool, resume_handle: Option<&str>) -> String {
    setup_message_opts(model, target_lang, echo_target, Some(resume_handle))
}

/// `resumption = None` omits the `sessionResumption` field entirely.
pub(crate) fn setup_message_opts(
    model: &str,
    target_lang: &str,
    echo_target: bool,
    resumption: Option<Option<&str>>,
) -> String {
    let mut setup = json!({
        "model": format!("models/{}", model.trim_start_matches("models/")),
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
                        let pcm = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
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

/// One second of 100 ms chunks.
pub const AUDIO_QUEUE_CHUNKS: usize = 10;
const MAX_BACKOFF_STEPS: u32 = 30;

#[derive(Clone)]
pub struct LiveConfig {
    pub api_key: String,
    pub model: String,
    pub target_lang: String,
    pub echo_target: bool,
    pub endpoint: String,
    /// First reconnect delay; doubles up to 30x this value.
    pub backoff_base: Duration,
    /// Max time for the WebSocket handshake and for any single send/close.
    pub io_timeout: Duration,
    /// Max time between sending setup and receiving setupComplete.
    pub setup_timeout: Duration,
    /// A connection must stay up this long before the backoff resets.
    pub healthy_after: Duration,
}

impl LiveConfig {
    pub fn new(api_key: String, model: String, target_lang: String) -> Self {
        Self {
            api_key,
            model,
            target_lang,
            echo_target: false,
            endpoint: LIVE_ENDPOINT.to_string(),
            backoff_base: Duration::from_secs(1),
            io_timeout: Duration::from_secs(5),
            setup_timeout: Duration::from_secs(10),
            healthy_after: Duration::from_secs(30),
        }
    }
}

impl std::fmt::Debug for LiveConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveConfig")
            .field("model", &self.model)
            .field("target_lang", &self.target_lang)
            .field("echo_target", &self.echo_target)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

pub struct LiveHandle {
    /// 100 ms PCM16 chunks at 16 kHz. Use `try_send`; a full queue means drop.
    pub audio_tx: mpsc::Sender<Vec<i16>>,
    pub events_rx: mpsc::UnboundedReceiver<LiveEvent>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    join: JoinHandle<()>,
}

impl LiveHandle {
    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let _ = self.join.await;
    }
}

/// Start a session task. Must be called inside a tokio runtime.
pub fn spawn_live_translate(cfg: LiveConfig) -> LiveHandle {
    let (audio_tx, audio_rx) = mpsc::channel(AUDIO_QUEUE_CHUNKS);
    let (ev_tx, events_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let join = tokio::spawn(run(cfg, audio_rx, ev_tx, shutdown_rx));
    LiveHandle { audio_tx, events_rx, shutdown_tx: Some(shutdown_tx), join }
}

enum Exit {
    Shutdown,
    Auth(String),
    Retry {
        /// The resume handle we sent failed; never send it again.
        drop_handle: bool,
        /// The server does not understand `sessionResumption` at all.
        disable_resumption: bool,
    },
}

const RETRY: Exit = Exit::Retry { drop_handle: false, disable_resumption: false };

fn backoff(base: Duration, attempt: u32) -> Duration {
    let steps = 1u32 << (attempt.saturating_sub(1)).min(5);
    base * steps.min(MAX_BACKOFF_STEPS)
}

fn is_auth_close(code: CloseCode, reason: &str) -> bool {
    code == CloseCode::Policy || reason.to_ascii_lowercase().contains("api key")
}

async fn run(
    cfg: LiveConfig,
    mut audio_rx: mpsc::Receiver<Vec<i16>>,
    ev_tx: mpsc::UnboundedSender<LiveEvent>,
    mut shutdown_rx: oneshot::Receiver<()>,
) {
    let emit = |e: LiveEvent| {
        let _ = ev_tx.send(e);
    };
    let mut handle: Option<String> = None;
    let mut use_resumption = true;
    let mut attempt: u32 = 0;
    emit(LiveEvent::Connection(ConnState::Connecting));
    loop {
        let mut connected_at: Option<Instant> = None;
        let exit =
            connect_once(&cfg, &mut audio_rx, &emit, &mut shutdown_rx, &mut handle, use_resumption, &mut connected_at)
                .await;
        // Only a connection that stayed up resets the backoff; a server that
        // accepts setup and then drops us immediately must still back off.
        if connected_at.is_some_and(|t| t.elapsed() >= cfg.healthy_after) {
            attempt = 0;
        }
        match exit {
            Exit::Shutdown => return,
            Exit::Auth(reason) => {
                emit(LiveEvent::Connection(ConnState::Failed { reason, auth: true }));
                return;
            }
            Exit::Retry { drop_handle, disable_resumption } => {
                if drop_handle || disable_resumption {
                    handle = None;
                }
                if disable_resumption {
                    use_resumption = false;
                }
            }
        }
        attempt += 1;
        emit(LiveEvent::Connection(ConnState::Reconnecting { attempt }));
        let sleep = tokio::time::sleep(backoff(cfg.backoff_base, attempt));
        tokio::pin!(sleep);
        // Discard audio captured while disconnected: it must never be sent late.
        loop {
            tokio::select! {
                _ = &mut sleep => break,
                _ = &mut shutdown_rx => return,
                a = audio_rx.recv() => if a.is_none() { return },
            }
        }
    }
}

async fn connect_once(
    cfg: &LiveConfig,
    audio_rx: &mut mpsc::Receiver<Vec<i16>>,
    emit: &impl Fn(LiveEvent),
    shutdown_rx: &mut oneshot::Receiver<()>,
    handle: &mut Option<String>,
    use_resumption: bool,
    connected_at: &mut Option<Instant>,
) -> Exit {
    let used_handle = use_resumption && handle.is_some();
    // Any failure before setupComplete while resuming means the handle is suspect.
    let early_fail = Exit::Retry { drop_handle: used_handle, disable_resumption: false };
    let mut req = match cfg.endpoint.as_str().into_client_request() {
        Ok(r) => r,
        Err(e) => return Exit::Auth(format!("invalid endpoint: {e}")),
    };
    let Ok(key) = HeaderValue::from_str(&cfg.api_key) else {
        return Exit::Auth("API key contains invalid characters".into());
    };
    req.headers_mut().insert("x-goog-api-key", key);

    let io = cfg.io_timeout;
    let ws = tokio::select! {
        r = tokio::time::timeout(io, tokio_tungstenite::connect_async(req)) => r,
        _ = &mut *shutdown_rx => return Exit::Shutdown,
    };
    let mut ws = match ws {
        Ok(Ok((ws, _))) => ws,
        Ok(Err(WsError::Http(resp))) if matches!(resp.status().as_u16(), 401 | 403) => {
            return Exit::Auth(format!("HTTP {}", resp.status()));
        }
        Ok(Err(e)) => {
            tracing::warn!("gemini connect failed: {e}");
            return early_fail;
        }
        Err(_) => {
            tracing::warn!("gemini connect timed out");
            return early_fail;
        }
    };

    let resumption = use_resumption.then_some(handle.as_deref());
    let setup = setup_message_opts(&cfg.model, &cfg.target_lang, cfg.echo_target, resumption);
    if !matches!(tokio::time::timeout(io, ws.send(Message::Text(setup.into()))).await, Ok(Ok(()))) {
        return early_fail;
    }

    let mut ready = false;
    let setup_deadline = tokio::time::sleep(cfg.setup_timeout);
    tokio::pin!(setup_deadline);
    loop {
        tokio::select! {
            _ = &mut *shutdown_rx => {
                let _ = tokio::time::timeout(io, ws.close(None)).await;
                return Exit::Shutdown;
            }
            _ = &mut setup_deadline, if !ready => {
                tracing::warn!("gemini setup timed out");
                return early_fail;
            }
            chunk = audio_rx.recv() => {
                let Some(chunk) = chunk else { return Exit::Shutdown };
                // Before setupComplete, audio is dropped (stale-audio rule).
                if ready {
                    let sent = tokio::time::timeout(io, ws.send(Message::Text(audio_message(&chunk).into()))).await;
                    if !matches!(sent, Ok(Ok(()))) {
                        tracing::warn!("gemini send failed or stalled");
                        return RETRY;
                    }
                }
            }
            msg = ws.next() => {
                let text = match msg {
                    Some(Ok(Message::Text(t))) => t.to_string(),
                    Some(Ok(Message::Binary(b))) => String::from_utf8_lossy(&b).into_owned(),
                    Some(Ok(Message::Close(frame))) => {
                        let (code, reason) = frame
                            .map(|f| (f.code, f.reason.to_string()))
                            .unwrap_or((CloseCode::Normal, String::new()));
                        tracing::info!("gemini closed: {code} {reason}");
                        let lower = reason.to_ascii_lowercase();
                        if lower.contains("api key") {
                            return Exit::Auth(reason);
                        }
                        if !ready {
                            if lower.contains("resumption") {
                                return Exit::Retry { drop_handle: true, disable_resumption: true };
                            }
                            // A rejected resume handle must not look like a bad key.
                            if used_handle {
                                return early_fail;
                            }
                        }
                        if is_auth_close(code, &reason) {
                            return Exit::Auth(reason);
                        }
                        return if ready { RETRY } else { early_fail };
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => {
                        tracing::warn!("gemini socket error: {e}");
                        return if ready { RETRY } else { early_fail };
                    }
                    None => return if ready { RETRY } else { early_fail },
                };
                for ev in parse_server_message(&text) {
                    match &ev {
                        LiveEvent::SetupComplete => {
                            ready = true;
                            *connected_at = Some(Instant::now());
                            emit(LiveEvent::Connection(ConnState::Connected));
                        }
                        LiveEvent::ResumptionHandle(h) => *handle = Some(h.clone()),
                        LiveEvent::GoAway => {
                            emit(ev);
                            return RETRY;
                        }
                        _ => {}
                    }
                    emit(ev);
                }
            }
        }
    }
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
        let v = j(&setup_message(DEFAULT_LIVE_MODEL, "ja", false, None));
        assert_eq!(v["setup"]["model"], format!("models/{DEFAULT_LIVE_MODEL}"));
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
        let v = j(&setup_message(DEFAULT_LIVE_MODEL, "en", true, Some("h1")));
        assert_eq!(v["setup"]["sessionResumption"]["handle"], "h1");
        assert_eq!(v["setup"]["generationConfig"]["translationConfig"]["echoTargetLanguage"], true);
    }

    #[test]
    fn audio_message_roundtrip() {
        let v = j(&audio_message(&[1, -2, 300]));
        let a = &v["realtimeInput"]["audio"];
        assert_eq!(a["mimeType"], "audio/pcm;rate=16000");
        let bytes = base64::engine::general_purpose::STANDARD.decode(a["data"].as_str().unwrap()).unwrap();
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
        assert_eq!(parse_server_message(r#"{"serverContent":{"turnComplete":true}}"#), vec![LiveEvent::TurnComplete]);
        assert_eq!(
            parse_server_message(r#"{"sessionResumptionUpdate":{"newHandle":"h9","resumable":true}}"#),
            vec![LiveEvent::ResumptionHandle("h9".into())]
        );
        assert_eq!(parse_server_message(r#"{"sessionResumptionUpdate":{"newHandle":"h9","resumable":false}}"#), vec![]);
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

    #[test]
    fn backoff_doubles_and_caps() {
        let b = Duration::from_secs(1);
        let got: Vec<u64> = (1..=8).map(|a| backoff(b, a).as_secs()).collect();
        assert_eq!(got, vec![1, 2, 4, 8, 16, 30, 30, 30]);
    }
}
