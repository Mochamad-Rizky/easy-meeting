//! Outgoing pipeline: mic → Gemini Live Translate → BlackHole (+ transcript to UI).

use std::sync::Arc;
use std::time::{Duration, Instant};

use em_core::audio::chunker::Chunker;
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::{f32_to_i16, i16_to_f32};
use em_core::audio::resample::StreamResampler;
use em_core::audio::{CHUNK_SAMPLES, GEMINI_IN_HZ, GEMINI_OUT_HZ};
use em_core::gemini::{spawn_live_translate, ConnState, LiveConfig, LiveEvent};
use em_core::router::{OutgoingRouter, Routing};
use em_core::transcript::{Direction, TranscriptBuilder};
use parking_lot::Mutex;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, oneshot};

use crate::audio_io::{start_audio, AudioError, AudioStreams};
use crate::commands::publish;
use crate::state::{AppState, SessionState};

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

pub struct OutgoingSession {
    audio: AudioStreams,
    stop_tx: oneshot::Sender<()>,
    events_task: tauri::async_runtime::JoinHandle<()>,
    pub mixer: OutputMixer,
}

impl OutgoingSession {
    pub async fn start(
        app: AppHandle,
        cfg: SessionConfig,
        router: Arc<Mutex<OutgoingRouter>>,
        api_key: String,
    ) -> anyhow::Result<Self> {
        let (mic_tx, mut mic_rx) = mpsc::channel::<Vec<f32>>(64);
        let (err_tx, mut err_rx) = mpsc::unbounded_channel::<AudioError>();
        let audio = start_audio(mic_tx, err_tx)?;
        router.lock().blackhole_available = audio.blackhole;

        let mut live = spawn_live_translate(LiveConfig::new(api_key, cfg.their_lang.clone()));
        let audio_tx = live.audio_tx.clone();

        // Mic → passthrough + Gemini.
        let mixer = audio.mixer.clone();
        let r = router.clone();
        let (mic_hz, out_hz) = (audio.mic_hz, audio.out_hz);
        tauri::async_runtime::spawn(async move {
            let (Ok(mut to_gemini), Ok(mut to_out)) =
                (StreamResampler::new(mic_hz, GEMINI_IN_HZ), StreamResampler::new(mic_hz, out_hz))
            else {
                return;
            };
            let mut chunker = Chunker::new(CHUNK_SAMPLES);
            while let Some(block) = mic_rx.recv().await {
                let routing = r.lock().decide();
                let (out, gem) = route_mic_block(routing, &block);
                if let Some(o) = out {
                    mixer.push_passthrough(&to_out.process(&o));
                }
                if let Some(g) = gem {
                    chunker.push(&f32_to_i16(&to_gemini.process(&g)));
                    while let Some(c) = chunker.pop_chunk() {
                        let _ = audio_tx.try_send(c);
                    }
                }
            }
        });

        // Gemini events → BlackHole + transcript + status.
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        let mixer = audio.mixer.clone();
        let r = router.clone();
        let events_task = tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let mut builder = TranscriptBuilder::new(Direction::Me);
            let mut tick = tokio::time::interval(Duration::from_millis(250));
            let Ok(mut to_out) = StreamResampler::new(GEMINI_OUT_HZ, out_hz) else { return };
            loop {
                tokio::select! {
                    _ = &mut stop_rx => {
                        live.shutdown().await;
                        break;
                    }
                    _ = tick.tick() => {
                        if let Some(line) = builder.tick(Instant::now()) {
                            let _ = app.emit("transcript", &line);
                        }
                    }
                    Some(err) = err_rx.recv() => {
                        let msg = match err {
                            AudioError::Output(e) => {
                                r.lock().blackhole_available = false;
                                mixer.cancel_translation();
                                tracing::warn!("blackhole output error: {e}");
                                "BlackHole terputus — mode Teks".to_string()
                            }
                            AudioError::Input(e) => format!("Mikrofon bermasalah: {e}"),
                        };
                        state.runtime.lock().last_error = Some(msg);
                        publish(&app, &state);
                    }
                    ev = live.events_rx.recv() => {
                        let Some(ev) = ev else { break };
                        match &ev {
                            LiveEvent::Audio(pcm) => {
                                if r.lock().decide().translation_to_output {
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
                    }
                }
            }
        });

        Ok(Self { audio: audio.streams, stop_tx, events_task, mixer: audio.mixer })
    }

    pub async fn stop(self) {
        let _ = self.stop_tx.send(());
        let _ = self.events_task.await;
        self.audio.stop();
    }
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
