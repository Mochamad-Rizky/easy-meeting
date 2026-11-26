//! Child-process client for the Swift helper.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};

use super::protocol::{audio_command, decode_pcm, start_speech, HelperCommand, HelperEvent, Pace};

#[derive(Debug, Clone, PartialEq)]
pub enum SpeechEvent {
    Partial(String),
    Final(String),
    /// System-voice PCM16 mono at `rate` Hz for `speak` request `id`.
    Audio { id: u64, samples: Vec<i16>, rate: u32 },
    SpeechDone { id: u64 },
    Error(String),
    /// The helper process ended.
    Exited,
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<String, String>>>>>;

pub struct AppleHelper {
    tx: mpsc::UnboundedSender<String>,
    pending: Pending,
    next_id: AtomicU64,
    _child: Child,
}

const TRANSLATE_TIMEOUT: Duration = Duration::from_secs(10);

impl AppleHelper {
    /// Spawn the helper (must run inside a tokio runtime). It exits when we drop stdin.
    pub fn spawn(program: &Path, args: &[&str]) -> anyhow::Result<(Self, mpsc::UnboundedReceiver<SpeechEvent>)> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or_else(|| anyhow::anyhow!("helper has no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow::anyhow!("helper has no stdout"))?;
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));

        tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() || stdin.write_all(b"\n").await.is_err() {
                    break;
                }
                let _ = stdin.flush().await;
            }
        });

        let p = pending.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(ev) = serde_json::from_str::<HelperEvent>(&line) else {
                    tracing::warn!("helper: unparsable line");
                    continue;
                };
                let out = match ev {
                    HelperEvent::Ready => None,
                    HelperEvent::Partial { text } => Some(SpeechEvent::Partial(text)),
                    HelperEvent::Final { text } => Some(SpeechEvent::Final(text)),
                    HelperEvent::Translation { id, text } => {
                        if let Some(s) = p.lock().remove(&id) {
                            let _ = s.send(Ok(text));
                        }
                        None
                    }
                    HelperEvent::SpeechAudio { id, pcm, rate } => {
                        Some(SpeechEvent::Audio { id, samples: decode_pcm(&pcm), rate })
                    }
                    HelperEvent::SpeechDone { id } => Some(SpeechEvent::SpeechDone { id }),
                    HelperEvent::Error { id: Some(id), message } => {
                        match p.lock().remove(&id) {
                            Some(s) => {
                                let _ = s.send(Err(message));
                                None
                            }
                            None => Some(SpeechEvent::Error(message)),
                        }
                    }
                    HelperEvent::Error { id: None, message } => Some(SpeechEvent::Error(message)),
                };
                if let Some(e) = out {
                    let _ = ev_tx.send(e);
                }
            }
            for (_, s) in p.lock().drain() {
                let _ = s.send(Err("helper exited".into()));
            }
            let _ = ev_tx.send(SpeechEvent::Exited);
        });

        Ok((Self { tx, pending, next_id: AtomicU64::new(1), _child: child }, ev_rx))
    }

    fn send(&self, cmd: &HelperCommand) {
        if let Ok(line) = serde_json::to_string(cmd) {
            let _ = self.tx.send(line);
        }
    }

    /// (Re)start dictation; also used to switch language or pace mid-session.
    pub fn start_speech(&self, locale: &str, pace: Pace) {
        self.send(&start_speech(locale, pace));
    }

    pub fn stop_speech(&self) {
        self.send(&HelperCommand::StopSpeech);
    }

    /// PCM16 mono 16 kHz from the mic.
    pub fn send_audio(&self, samples: &[i16]) {
        self.send(&audio_command(samples));
    }

    pub async fn translate(&self, text: &str, source: &str, target: &str) -> anyhow::Result<String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (s, r) = oneshot::channel();
        self.pending.lock().insert(id, s);
        self.send(&HelperCommand::Translate { id, text: text.into(), source: source.into(), target: target.into() });
        match tokio::time::timeout(TRANSLATE_TIMEOUT, r).await {
            Ok(Ok(Ok(t))) => Ok(t),
            Ok(Ok(Err(e))) => anyhow::bail!("terjemahan gagal: {e}"),
            Ok(Err(_)) => anyhow::bail!("helper exited"),
            Err(_) => {
                self.pending.lock().remove(&id);
                anyhow::bail!("terjemahan timeout")
            }
        }
    }

    /// Speak with the macOS system voice; audio arrives as `SpeechEvent::Audio` with this id.
    pub fn speak(&self, text: &str, lang: &str) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.send(&HelperCommand::Speak { id, text: text.into(), lang: lang.into() });
        id
    }

    pub fn cancel_speak(&self) {
        self.send(&HelperCommand::CancelSpeak);
    }
}
