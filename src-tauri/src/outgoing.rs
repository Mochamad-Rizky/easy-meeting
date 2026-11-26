//! Outgoing pipeline, fully offline:
//! mic → Apple dictation (helper) → Apple Translation → clone voice or system voice → BlackHole.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use em_core::apple::helper::{AppleHelper, SpeechEvent};
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::i16_to_f32;
use em_core::audio::resample::StreamResampler;
use em_core::audio::CLONE_OUT_HZ;
use em_core::error::{AppError, ErrorCode};
use em_core::router::{OutgoingRouter, Routing};
use em_core::transcript::{next_line_id, now_ms, Direction, LineStatus, TranscriptLine};
use em_core::voice::queue::CloneQueue;
use parking_lot::Mutex;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, oneshot};

use crate::commands::publish;
use crate::engine::{AudioEngine, AudioSink};
use crate::state::{AppState, SessionState};
use crate::voice::{choose_audio_source, AudioSource};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    pub my_lang: String,
    pub their_lang: String,
}

/// Split one mic block into (to virtual-mic output, to the translator).
pub fn route_mic_block(routing: Routing, block: &[f32]) -> (Option<Vec<f32>>, Option<Vec<f32>>) {
    (routing.mic_to_output.then(|| block.to_vec()), routing.mic_to_translator.then(|| block.to_vec()))
}

/// Apple dictation gives no punctuation for Indonesian; a final period keeps
/// Apple Translate's Japanese polite instead of casual.
pub fn with_terminal_period(text: &str) -> String {
    let t = text.trim();
    if t.ends_with(['.', '?', '!', '。', '？', '！']) {
        t.to_string()
    } else {
        format!("{t}.")
    }
}

pub fn speech_locale(lang: &str) -> &'static str {
    match lang {
        "id" => "id-ID",
        "ja" => "ja-JP",
        _ => "en-US",
    }
}

/// Dev layout: helper built with `swift build -c release --package-path apple-helper`.
pub fn helper_path() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../apple-helper/.build/release/EasyMeetingApple"))
}

fn audio_source(state: &AppState) -> AudioSource {
    let v = state.voice.lock();
    choose_audio_source(v.source, v.engine_ready())
}

/// Speaks a finished translation with the chosen voice.
#[derive(Clone)]
struct Speaker {
    app: AppHandle,
    helper: Arc<AppleHelper>,
    clone_tx: mpsc::UnboundedSender<Vec<i16>>,
}

impl Speaker {
    fn speak(&self, text: String) {
        let state = self.app.state::<AppState>();
        let their_lang = state.router.lock().their_lang.clone();
        match audio_source(&state) {
            AudioSource::Clone => {
                let client = state.voice.lock().client.clone();
                let mut q = state.clone_queue.lock();
                if q.is_none() {
                    if let Some(c) = client {
                        *q = Some(CloneQueue::spawn(c, their_lang.clone(), self.clone_tx.clone()));
                    }
                }
                match q.as_ref() {
                    Some(q) => {
                        q.set_lang(their_lang);
                        q.say(text);
                    }
                    None => {
                        drop(q);
                        self.system(text, &their_lang, &state);
                    }
                }
            }
            AudioSource::System => self.system(text, &their_lang, &state),
        }
    }

    fn system(&self, text: String, lang: &str, state: &AppState) {
        let id = self.helper.speak(&text, lang);
        state.system_speech.lock().insert(id);
    }
}

pub struct OutgoingSession {
    sink: AudioSink,
    stop_tx: oneshot::Sender<()>,
    events_task: tauri::async_runtime::JoinHandle<()>,
    clone_audio_task: tauri::async_runtime::JoinHandle<()>,
    app: AppHandle,
}

impl OutgoingSession {
    /// Spawns the Apple helper and wires it to the persistent audio engine.
    pub fn start(
        app: AppHandle,
        cfg: SessionConfig,
        router: Arc<Mutex<OutgoingRouter>>,
        engine: &AudioEngine,
    ) -> anyhow::Result<Self> {
        let exe = helper_path();
        if !exe.is_file() {
            anyhow::bail!(
                "helper Apple belum di-build — jalankan `swift build -c release --package-path apple-helper`"
            );
        }
        let (helper, mut events) = AppleHelper::spawn(&exe, &[])?;
        let helper = Arc::new(helper);
        let pace = *app.state::<AppState>().pace.lock();
        helper.start_speech(speech_locale(&cfg.my_lang), pace);
        *engine.sink.lock() = Some(helper.clone());
        let state = app.state::<AppState>();
        *state.helper.lock() = Some(helper.clone());

        let mixer: OutputMixer = engine.mixer.clone();
        let out_hz = engine.out_hz;

        // Clone voice (PCM16 24 kHz) → BlackHole.
        let (clone_tx, mut clone_rx) = mpsc::unbounded_channel::<Vec<i16>>();
        let (m2, r2) = (mixer.clone(), router.clone());
        let clone_audio_task = tauri::async_runtime::spawn(async move {
            let Ok(mut to_out) = StreamResampler::new(CLONE_OUT_HZ, out_hz) else { return };
            while let Some(pcm) = clone_rx.recv().await {
                if r2.lock().decide().translation_to_output {
                    m2.push_translation(&to_out.process(&i16_to_f32(&pcm)));
                }
            }
        });

        let speaker = Speaker { app: app.clone(), helper: helper.clone(), clone_tx };
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        let session_app = app.clone();
        let events_task = tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let mut line_id = next_line_id();
            let mut line_at: Option<u64> = None;
            let mut resamplers: HashMap<u32, StreamResampler> = HashMap::new();
            {
                let mut rt = state.runtime.lock();
                rt.session = SessionState::Live;
                rt.session_started_ms = Some(now_ms());
            }
            publish(&app, &state);
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    ev = events.recv() => {
                        let Some(ev) = ev else { break };
                        match ev {
                            SpeechEvent::Partial(text) => {
                                let at = *line_at.get_or_insert_with(now_ms);
                                let line = TranscriptLine::new(line_id, Direction::Me, text, at);
                                let _ = app.emit("transcript", &line);
                            }
                            SpeechEvent::Final(text) => {
                                let id = line_id;
                                line_id = next_line_id();
                                let at = line_at.take().unwrap_or_else(now_ms);
                                let line = TranscriptLine::new(id, Direction::Me, text.clone(), at).with(LineStatus::Translating, "");
                                let _ = app.emit("transcript", &line);
                                let (source, target) = {
                                    let r = router.lock();
                                    (r.my_lang.clone(), r.their_lang.clone())
                                };
                                if source == target {
                                    continue;
                                }
                                let epoch = state.cancel_epoch.load(Ordering::SeqCst);
                                let (app2, helper2, speaker2, router2) = (app.clone(), helper.clone(), speaker.clone(), router.clone());
                                tauri::async_runtime::spawn(async move {
                                    let state = app2.state::<AppState>();
                                    match helper2.translate(&with_terminal_period(&text), &source, &target).await {
                                        Ok(translated) => {
                                            let current = state.cancel_epoch.load(Ordering::SeqCst) == epoch;
                                            let to_output = router2.lock().decide().translation_to_output;
                                            let status = if current { LineStatus::Done } else { LineStatus::Cancelled };
                                            let line = TranscriptLine::new(id, Direction::Me, text, at).with(status, translated.clone());
                                            let _ = app2.emit("transcript", &line);
                                            if current && to_output {
                                                speaker2.speak(translated);
                                            }
                                        }
                                        Err(e) => {
                                            tracing::warn!("translate failed: {e}");
                                            let line = TranscriptLine::new(id, Direction::Me, text, at).with(LineStatus::Failed, "");
                                            let _ = app2.emit("transcript", &line);
                                            state.runtime.lock().last_error = Some(AppError::new(ErrorCode::TranslateFailed, e));
                                            publish(&app2, &state);
                                        }
                                    }
                                });
                            }
                            SpeechEvent::Audio { id, samples, rate } => {
                                if !state.system_speech.lock().contains(&id) || !router.lock().decide().translation_to_output {
                                    continue;
                                }
                                let rs = resamplers.entry(rate).or_insert_with(|| {
                                    StreamResampler::new(rate, out_hz).expect("resampler")
                                });
                                mixer.push_translation(&rs.process(&i16_to_f32(&samples)));
                            }
                            SpeechEvent::SpeechDone { id } => {
                                state.system_speech.lock().remove(&id);
                            }
                            SpeechEvent::Error(msg) => {
                                tracing::warn!("helper: {msg}");
                                state.runtime.lock().last_error = Some(AppError::new(ErrorCode::HelperError, msg));
                                publish(&app, &state);
                            }
                            SpeechEvent::Exited => {
                                state.runtime.lock().session = SessionState::Failed { error: AppError::code(ErrorCode::HelperStopped) };
                                publish(&app, &state);
                                break;
                            }
                        }
                    }
                }
            }
        });

        Ok(Self { sink: engine.sink.clone(), stop_tx, events_task, clone_audio_task, app: session_app })
    }

    pub async fn stop(self) {
        *self.sink.lock() = None;
        let _ = self.stop_tx.send(());
        let _ = self.events_task.await;
        let state = self.app.state::<AppState>();
        if let Some(q) = state.clone_queue.lock().take() {
            q.cancel();
        }
        // Dropping the last Arc closes the helper's stdin; it exits on its own.
        state.helper.lock().take();
        state.system_speech.lock().clear();
        self.clone_audio_task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::Routing;

    fn rt(o: bool, g: bool, t: bool) -> Routing {
        Routing { mic_to_output: o, mic_to_translator: g, translation_to_output: t }
    }

    #[test]
    fn route_voice_sends_only_to_translator() {
        let (out, tr) = route_mic_block(rt(false, true, true), &[0.1, 0.2]);
        assert_eq!(out, None);
        assert_eq!(tr, Some(vec![0.1, 0.2]));
    }

    #[test]
    fn route_text_sends_to_both() {
        let (out, tr) = route_mic_block(rt(true, true, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(tr, Some(vec![0.1]));
    }

    #[test]
    fn route_off_passthrough_only() {
        let (out, tr) = route_mic_block(rt(true, false, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(tr, None);
    }

    #[test]
    fn route_muted_drops_everything() {
        assert_eq!(route_mic_block(rt(false, false, false), &[0.1]), (None, None));
    }

    #[test]
    fn adds_period_so_apple_translate_stays_formal() {
        // Measured: unpunctuated dictation gave casual Japanese; with "." it is polite.
        assert_eq!(with_terminal_period("Baik terima kasih"), "Baik terima kasih.");
        assert_eq!(with_terminal_period("Apa kabar?"), "Apa kabar?");
        assert_eq!(with_terminal_period("Selesai!"), "Selesai!");
        assert_eq!(with_terminal_period("Sudah."), "Sudah.");
        assert_eq!(with_terminal_period("  spasi  "), "spasi.");
    }

    #[test]
    fn maps_languages_to_dictation_locales() {
        assert_eq!(speech_locale("id"), "id-ID");
        assert_eq!(speech_locale("en"), "en-US");
        assert_eq!(speech_locale("ja"), "ja-JP");
    }
}
