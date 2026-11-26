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

use super::protocol::{
    audio_command, decode_pcm, start_speech, AudioApp, HelperCommand, HelperEvent, Pace, Stream, PROTOCOL_VERSION,
};

#[derive(Debug, Clone, PartialEq)]
pub enum SpeechEvent {
    /// The user's speech (mic stream).
    Partial(String),
    Final(String),
    /// Participants' speech (process-tap stream).
    ThemPartial(String),
    ThemFinal(String),
    SpeechReady {
        stream: Stream,
    },
    /// A dictation model is downloading (first use of a language).
    SpeechDownload {
        stream: Stream,
        percent: u8,
    },
    TapStarted(Vec<String>),
    TapStopped,
    TapFailed(String),
    AudioApps(Vec<AudioApp>),
    /// System-voice PCM16 mono at `rate` Hz for `speak` request `id`.
    Audio {
        id: u64,
        samples: Vec<i16>,
        rate: u32,
    },
    SpeechDone {
        id: u64,
    },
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
                    HelperEvent::Ready { protocol } if protocol < PROTOCOL_VERSION => Some(SpeechEvent::Error(
                        format!("helper protocol {protocol}, app needs {PROTOCOL_VERSION}: rebuild apple-helper"),
                    )),
                    HelperEvent::Ready { .. } => None,
                    HelperEvent::SpeechReady { stream, .. } => Some(SpeechEvent::SpeechReady { stream }),
                    HelperEvent::SpeechDownload { stream, percent, .. } => {
                        Some(SpeechEvent::SpeechDownload { stream, percent })
                    }
                    HelperEvent::Partial { stream: Stream::Me, text } => Some(SpeechEvent::Partial(text)),
                    HelperEvent::Final { stream: Stream::Me, text } => Some(SpeechEvent::Final(text)),
                    HelperEvent::Partial { stream: Stream::Them, text } => Some(SpeechEvent::ThemPartial(text)),
                    HelperEvent::Final { stream: Stream::Them, text } => Some(SpeechEvent::ThemFinal(text)),
                    HelperEvent::TapStarted { apps } => Some(SpeechEvent::TapStarted(apps)),
                    HelperEvent::TapStopped => Some(SpeechEvent::TapStopped),
                    HelperEvent::TapFailed { message } => Some(SpeechEvent::TapFailed(message)),
                    HelperEvent::AudioApps { apps } => Some(SpeechEvent::AudioApps(apps)),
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
                    HelperEvent::Error { id: Some(id), message } => match p.lock().remove(&id) {
                        Some(s) => {
                            let _ = s.send(Err(message));
                            None
                        }
                        None => Some(SpeechEvent::Error(message)),
                    },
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

    /// (Re)start the user's dictation; also used to switch language or pace mid-session.
    pub fn start_speech(&self, locale: &str, pace: Pace) {
        self.send(&start_speech(Stream::Me, locale, pace));
    }

    pub fn stop_speech(&self) {
        self.send(&HelperCommand::StopSpeech { stream: Stream::Me });
    }

    /// Finalize the user's speech right now (end of push-to-talk).
    pub fn flush_speech(&self) {
        self.send(&HelperCommand::FlushSpeech { stream: Stream::Me });
    }

    /// Dictation of participants' speech, fed by the process tap.
    pub fn start_them_speech(&self, locale: &str, pace: Pace) {
        self.send(&start_speech(Stream::Them, locale, pace));
    }

    pub fn stop_them_speech(&self) {
        self.send(&HelperCommand::StopSpeech { stream: Stream::Them });
    }

    /// Tap the audio of these apps (bundle-id prefixes) or processes into the `them` stream.
    pub fn start_tap(&self, bundle_ids: &[String], pids: &[i32]) {
        self.send(&HelperCommand::StartTap { bundle_ids: bundle_ids.to_vec(), pids: pids.to_vec() });
    }

    pub fn stop_tap(&self) {
        self.send(&HelperCommand::StopTap);
    }

    pub fn list_audio_apps(&self) {
        self.send(&HelperCommand::ListAudioApps);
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
            Ok(Ok(Err(e))) => anyhow::bail!("translation failed: {e}"),
            Ok(Err(_)) => anyhow::bail!("helper exited"),
            Err(_) => {
                self.pending.lock().remove(&id);
                anyhow::bail!("translation timed out")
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
