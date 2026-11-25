//! Outgoing pipeline: mic → Gemini Live Translate → BlackHole (+ transcript to UI).

use std::sync::Arc;
use std::time::{Duration, Instant};

use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::i16_to_f32;
use em_core::audio::resample::StreamResampler;
use em_core::audio::GEMINI_OUT_HZ;
use em_core::gemini::{spawn_live_translate, ConnState, LiveConfig, LiveEvent};
use em_core::playback::PlaybackGate;
use em_core::router::{OutgoingRouter, Routing};
use em_core::transcript::{Direction, TranscriptBuilder};
use em_core::voice::queue::CloneQueue;
use em_core::voice::sentence::SentenceBuffer;
use parking_lot::Mutex;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::commands::publish;
use crate::engine::{AudioEngine, GeminiSlot};
use crate::state::{AppState, SessionState};
use crate::voice::{choose_audio_source, AudioSource, SourceLock};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    pub my_lang: String,
    pub their_lang: String,
}

/// Split one mic block into (to virtual-mic output, to Gemini).
pub fn route_mic_block(routing: Routing, block: &[f32]) -> (Option<Vec<f32>>, Option<Vec<f32>>) {
    (
        routing.mic_to_output.then(|| block.to_vec()),
        routing.mic_to_gemini.then(|| block.to_vec()),
    )
}

pub fn session_state_for(c: &ConnState) -> SessionState {
    match c {
        ConnState::Connecting => SessionState::Connecting,
        ConnState::Connected => SessionState::Live,
        ConnState::Reconnecting { attempt } => SessionState::Reconnecting { attempt: *attempt },
        ConnState::Failed { auth: true, .. } => SessionState::Failed { reason: "API key ditolak".into() },
        ConnState::Failed { reason, .. } => SessionState::Failed { reason: reason.clone() },
    }
}

/// One Gemini Live Translate link, attached to the persistent audio engine.
pub struct OutgoingSession {
    slot: GeminiSlot,
    stop_tx: oneshot::Sender<()>,
    events_task: tauri::async_runtime::JoinHandle<()>,
    clone_audio_task: tauri::async_runtime::JoinHandle<()>,
    app: AppHandle,
}

impl OutgoingSession {
    pub fn start(
        app: AppHandle,
        cfg: SessionConfig,
        router: Arc<Mutex<OutgoingRouter>>,
        api_key: String,
        engine: &AudioEngine,
        gate: Arc<PlaybackGate>,
    ) -> Self {
        let mut live = spawn_live_translate(LiveConfig::new(api_key, cfg.their_lang.clone()));
        *engine.gemini.lock() = Some(live.audio_tx.clone());

        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        let mixer: OutputMixer = engine.mixer.clone();
        let out_hz = engine.out_hz;

        // Clone speech (PCM16 24 kHz) → BlackHole, under the same routing as Gemini audio.
        let (clone_tx, mut clone_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
        let (m2, r2) = (mixer.clone(), router.clone());
        let clone_audio_task = tauri::async_runtime::spawn(async move {
            let Ok(mut to_out) = StreamResampler::new(GEMINI_OUT_HZ, out_hz) else { return };
            while let Some(pcm) = clone_rx.recv().await {
                if r2.lock().decide().translation_to_output {
                    m2.push_translation(&to_out.process(&i16_to_f32(&pcm)));
                }
            }
        });

        let their_lang = cfg.their_lang.clone();
        let session_app = app.clone();
        let events_task = tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let mut builder = TranscriptBuilder::new(Direction::Me);
            let mut sentences = SentenceBuffer::new();
            let mut source_lock = SourceLock::default();
            // Speak a finished sentence with the cloned voice, creating the queue lazily
            // (the voice engine may become ready mid-session).
            let speak = |sentence: String| {
                let client = state.voice.lock().client.clone();
                let mut q = state.clone_queue.lock();
                if q.is_none() {
                    if let Some(c) = client {
                        *q = Some(CloneQueue::spawn(c, their_lang.clone(), clone_tx.clone()));
                    }
                }
                if let Some(q) = q.as_ref() {
                    q.say(sentence);
                }
            };
            let mut tick = tokio::time::interval(Duration::from_millis(250));
            let Ok(mut to_out) = StreamResampler::new(GEMINI_OUT_HZ, out_hz) else { return };
            loop {
                tokio::select! {
                    _ = &mut stop_rx => {
                        live.shutdown().await;
                        break;
                    }
                    _ = tick.tick() => {
                        let now = Instant::now();
                        if let Some(line) = builder.tick(now) {
                            let _ = app.emit("transcript", &line);
                        }
                        if let Some(s) = sentences.tick(now) {
                            let source = source_lock.current().unwrap_or_else(|| audio_source(&state));
                            if !gate.discarding(now) && source == AudioSource::Clone {
                                speak(s);
                            }
                        }
                    }
                    ev = live.events_rx.recv() => {
                        let Some(ev) = ev else { break };
                        let now = Instant::now();
                        let admitted = gate.admit(&ev, now);
                        let live = audio_source(&state);
                        let source = match &ev {
                            LiveEvent::Audio(_) | LiveEvent::OutputTranscript { .. } => source_lock.source_for(live, now),
                            _ => source_lock.current().unwrap_or(live),
                        };
                        if source == AudioSource::Clone && !gate.discarding(now) {
                            match &ev {
                                LiveEvent::OutputTranscript { text, .. } => {
                                    for s in sentences.push(text, now) {
                                        speak(s);
                                    }
                                }
                                LiveEvent::TurnComplete => {
                                    if let Some(s) = sentences.flush() {
                                        speak(s);
                                    }
                                }
                                _ => {}
                            }
                        } else if gate.discarding(now) {
                            sentences = SentenceBuffer::new();
                        }
                        match &ev {
                            LiveEvent::Audio(pcm) => {
                                if source == AudioSource::Gemini
                                    && admitted
                                    && router.lock().decide().translation_to_output
                                {
                                    mixer.push_translation(&to_out.process(&i16_to_f32(pcm)));
                                }
                            }
                            LiveEvent::Connection(c) => {
                                {
                                    let mut rt = state.runtime.lock();
                                    rt.session = session_state_for(c);
                                    match c {
                                        ConnState::Failed { auth: true, .. } => rt.last_error = Some("API key ditolak".into()),
                                        ConnState::Connected => rt.last_error = None,
                                        _ => {}
                                    }
                                }
                                publish(&app, &state);
                            }
                            _ => {
                                if let Some(line) = builder.on_event(&ev, Instant::now()) {
                                    let _ = app.emit("transcript", &line);
                                }
                            }
                        }
                        if matches!(ev, LiveEvent::TurnComplete) {
                            source_lock.end_turn();
                        }
                    }
                }
            }
        });

        Self { slot: engine.gemini.clone(), stop_tx, events_task, clone_audio_task, app: session_app }
    }

    pub async fn stop(self) {
        *self.slot.lock() = None;
        let _ = self.stop_tx.send(());
        let _ = self.events_task.await;
        let state = self.app.state::<AppState>();
        if let Some(q) = state.clone_queue.lock().take() {
            q.cancel();
        }
        self.clone_audio_task.abort();
    }
}

fn audio_source(state: &AppState) -> AudioSource {
    let v = state.voice.lock();
    choose_audio_source(v.source, v.engine_ready())
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::Routing;

    fn rt(o: bool, g: bool, t: bool) -> Routing {
        Routing { mic_to_output: o, mic_to_gemini: g, translation_to_output: t }
    }

    #[test]
    fn route_voice_sends_only_to_gemini() {
        let (out, gem) = route_mic_block(rt(false, true, true), &[0.1, 0.2]);
        assert_eq!(out, None);
        assert_eq!(gem, Some(vec![0.1, 0.2]));
    }

    #[test]
    fn route_text_sends_to_both() {
        let (out, gem) = route_mic_block(rt(true, true, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(gem, Some(vec![0.1]));
    }

    #[test]
    fn route_off_passthrough_only() {
        let (out, gem) = route_mic_block(rt(true, false, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(gem, None);
    }

    #[test]
    fn route_muted_drops_everything() {
        assert_eq!(route_mic_block(rt(false, false, false), &[0.1]), (None, None));
    }

    #[test]
    fn conn_state_maps_to_session_state() {
        use em_core::gemini::ConnState;
        assert_eq!(session_state_for(&ConnState::Connected), SessionState::Live);
        assert_eq!(
            session_state_for(&ConnState::Reconnecting { attempt: 2 }),
            SessionState::Reconnecting { attempt: 2 }
        );
        assert_eq!(
            session_state_for(&ConnState::Failed { reason: "x".into(), auth: true }),
            SessionState::Failed { reason: "API key ditolak".into() }
        );
    }
}
