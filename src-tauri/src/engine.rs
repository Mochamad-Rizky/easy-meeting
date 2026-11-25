//! Persistent audio engine: mic capture + BlackHole output, alive across sessions so
//! the meeting hears the raw mic (passthrough) whenever no translation session runs.

use std::sync::Arc;

use em_core::audio::chunker::Chunker;
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::f32_to_i16;
use em_core::audio::resample::StreamResampler;
use em_core::audio::{CHUNK_SAMPLES, GEMINI_IN_HZ};
use em_core::router::OutgoingRouter;
use parking_lot::Mutex;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

use crate::audio_io::{start_audio, AudioError, AudioStreams};
use crate::commands::publish;
use crate::outgoing::route_mic_block;
use crate::state::AppState;

pub type GeminiSlot = Arc<Mutex<Option<mpsc::Sender<Vec<i16>>>>>;

pub struct AudioEngine {
    streams: AudioStreams,
    pub mixer: OutputMixer,
    pub out_hz: u32,
    pub blackhole: bool,
    pub gemini: GeminiSlot,
    /// When Some, mic audio (mono, `mic_hz`) is also collected for voice enrollment.
    pub recorder: Arc<Mutex<Option<Vec<f32>>>>,
    pub mic_hz: u32,
}

/// Enrollment recordings stop growing past this many seconds.
const MAX_RECORD_SECS: u32 = 35;

impl AudioEngine {
    /// Must be called inside the async runtime.
    pub fn start(app: AppHandle, router: Arc<Mutex<OutgoingRouter>>) -> anyhow::Result<Self> {
        let (mic_tx, mut mic_rx) = mpsc::channel::<Vec<f32>>(64);
        let (err_tx, mut err_rx) = mpsc::unbounded_channel::<AudioError>();
        let audio = start_audio(mic_tx, err_tx)?;
        router.lock().blackhole_available = audio.blackhole;
        let gemini: GeminiSlot = Arc::new(Mutex::new(None));
        let recorder: Arc<Mutex<Option<Vec<f32>>>> = Arc::new(Mutex::new(None));

        // Mic → passthrough and/or Gemini, per the router.
        let (mixer, slot, r, rec) = (audio.mixer.clone(), gemini.clone(), router.clone(), recorder.clone());
        let (mic_hz, out_hz) = (audio.mic_hz, audio.out_hz);
        tauri::async_runtime::spawn(async move {
            let (Ok(mut to_gemini), Ok(mut to_out)) =
                (StreamResampler::new(mic_hz, GEMINI_IN_HZ), StreamResampler::new(mic_hz, out_hz))
            else {
                return;
            };
            let mut chunker = Chunker::new(CHUNK_SAMPLES);
            let max_rec = (mic_hz * MAX_RECORD_SECS) as usize;
            while let Some(block) = mic_rx.recv().await {
                if let Some(buf) = rec.lock().as_mut() {
                    if buf.len() < max_rec {
                        buf.extend_from_slice(&block);
                    }
                }
                let routing = r.lock().decide();
                let (out, gem) = route_mic_block(routing, &block);
                if let Some(o) = out {
                    mixer.push_passthrough(&to_out.process(&o));
                }
                if let Some(g) = gem {
                    chunker.push(&f32_to_i16(&to_gemini.process(&g)));
                    let tx = slot.lock().clone();
                    while let Some(c) = chunker.pop_chunk() {
                        if let Some(tx) = &tx {
                            let _ = tx.try_send(c);
                        }
                    }
                }
            }
        });

        // Device errors → status.
        let (mixer, r) = (audio.mixer.clone(), router);
        tauri::async_runtime::spawn(async move {
            while let Some(err) = err_rx.recv().await {
                let state = app.state::<AppState>();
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
        });

        Ok(Self {
            streams: audio.streams,
            mixer: audio.mixer,
            out_hz: audio.out_hz,
            blackhole: audio.blackhole,
            gemini,
            recorder,
            mic_hz: audio.mic_hz,
        })
    }

    pub fn stop(self) {
        *self.gemini.lock() = None;
        self.streams.stop();
    }
}
