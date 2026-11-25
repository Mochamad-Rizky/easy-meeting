//! Long-lived Gemini Live Translate session with reconnect + resumption.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

use super::protocol::{audio_message, parse_server_message, setup_message_opts, ConnState, LiveEvent, LIVE_ENDPOINT};

/// One second of 100 ms chunks.
pub const AUDIO_QUEUE_CHUNKS: usize = 10;
const MAX_BACKOFF_STEPS: u32 = 30;

#[derive(Clone)]
pub struct LiveConfig {
    pub api_key: String,
    pub target_lang: String,
    pub echo_target: bool,
    pub endpoint: String,
    /// First reconnect delay; doubles up to 30x this value.
    pub backoff_base: Duration,
}

impl LiveConfig {
    pub fn new(api_key: String, target_lang: String) -> Self {
        Self {
            api_key,
            target_lang,
            echo_target: false,
            endpoint: LIVE_ENDPOINT.to_string(),
            backoff_base: Duration::from_secs(1),
        }
    }
}

impl std::fmt::Debug for LiveConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveConfig")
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
    static TLS_INIT: std::sync::Once = std::sync::Once::new();
    TLS_INIT.call_once(|| {
        // Fails only if another provider is already installed, which is fine.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let (audio_tx, audio_rx) = mpsc::channel(AUDIO_QUEUE_CHUNKS);
    let (ev_tx, events_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let join = tokio::spawn(run(cfg, audio_rx, ev_tx, shutdown_rx));
    LiveHandle { audio_tx, events_rx, shutdown_tx: Some(shutdown_tx), join }
}

enum Exit {
    Shutdown,
    Auth(String),
    Retry { resumption_rejected: bool },
}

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
        let exit = connect_once(&cfg, &mut audio_rx, &emit, &mut shutdown_rx, &mut handle, use_resumption, &mut attempt).await;
        match exit {
            Exit::Shutdown => return,
            Exit::Auth(reason) => {
                emit(LiveEvent::Connection(ConnState::Failed { reason, auth: true }));
                return;
            }
            Exit::Retry { resumption_rejected } => {
                if resumption_rejected {
                    use_resumption = false;
                    handle = None;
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
    attempt: &mut u32,
) -> Exit {
    let retry = Exit::Retry { resumption_rejected: false };
    let mut req = match cfg.endpoint.as_str().into_client_request() {
        Ok(r) => r,
        Err(e) => return Exit::Auth(format!("endpoint tidak valid: {e}")),
    };
    let Ok(key) = HeaderValue::from_str(&cfg.api_key) else {
        return Exit::Auth("API key berisi karakter tidak valid".into());
    };
    req.headers_mut().insert("x-goog-api-key", key);

    let ws = tokio::select! {
        r = tokio_tungstenite::connect_async(req) => r,
        _ = &mut *shutdown_rx => return Exit::Shutdown,
    };
    let mut ws = match ws {
        Ok((ws, _)) => ws,
        Err(WsError::Http(resp)) if matches!(resp.status().as_u16(), 401 | 403) => {
            return Exit::Auth(format!("HTTP {}", resp.status()));
        }
        Err(e) => {
            tracing::warn!("gemini connect failed: {e}");
            return retry;
        }
    };

    let resumption = use_resumption.then_some(handle.as_deref());
    let setup = setup_message_opts(&cfg.target_lang, cfg.echo_target, resumption);
    if ws.send(Message::Text(setup.into())).await.is_err() {
        return retry;
    }

    let mut ready = false;
    loop {
        tokio::select! {
            _ = &mut *shutdown_rx => {
                let _ = ws.close(None).await;
                return Exit::Shutdown;
            }
            chunk = audio_rx.recv() => {
                let Some(chunk) = chunk else { return Exit::Shutdown };
                // Before setupComplete, audio is dropped (stale-audio rule).
                if ready && ws.send(Message::Text(audio_message(&chunk).into())).await.is_err() {
                    return retry;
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
                        if is_auth_close(code, &reason) {
                            return Exit::Auth(reason);
                        }
                        let rejected = !ready && reason.to_ascii_lowercase().contains("resumption");
                        tracing::info!("gemini closed: {code} {reason}");
                        return Exit::Retry { resumption_rejected: rejected };
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => {
                        tracing::warn!("gemini socket error: {e}");
                        return retry;
                    }
                    None => return retry,
                };
                for ev in parse_server_message(&text) {
                    match &ev {
                        LiveEvent::SetupComplete => {
                            ready = true;
                            *attempt = 0;
                            emit(LiveEvent::Connection(ConnState::Connected));
                        }
                        LiveEvent::ResumptionHandle(h) => *handle = Some(h.clone()),
                        LiveEvent::GoAway => {
                            emit(ev);
                            return retry;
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

    #[test]
    fn backoff_doubles_and_caps() {
        let b = Duration::from_secs(1);
        let got: Vec<u64> = (1..=8).map(|a| backoff(b, a).as_secs()).collect();
        assert_eq!(got, vec![1, 2, 4, 8, 16, 30, 30, 30]);
    }
}
