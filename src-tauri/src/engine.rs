//! Persistent audio engine: mic capture + BlackHole output, alive across sessions so
//! the meeting hears the raw mic (passthrough) whenever no translation session runs.

use std::sync::Arc;

use em_core::apple::helper::AppleHelper;
use em_core::audio::chunker::Chunker;
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::f32_to_i16;
use em_core::audio::resample::StreamResampler;
use em_core::audio::{CHUNK_SAMPLES, HELPER_IN_HZ};
use em_core::error::{AppError, ErrorCode};
use em_core::router::OutgoingRouter;
use parking_lot::Mutex;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

use crate::audio_io::{start_audio, AudioError, AudioStreams};
use crate::commands::publish;
use crate::outgoing::route_mic_block;
use crate::state::AppState;

/// Where translated-mic audio goes while a session runs.
#[derive(Clone)]
pub enum Sink {
    /// Apple dictation in the Swift helper (local pipeline).
    Helper(Arc<AppleHelper>),
    /// A speech-to-speech provider (100 ms PCM16 chunks at 16 kHz). Full queue → drop:
    /// late audio must never be sent.
    Live(mpsc::Sender<Vec<i16>>),
}

impl Sink {
    pub fn send(&self, chunk: &[i16]) {
        match self {
            Sink::Helper(h) => h.send_audio(chunk),
            Sink::Live(tx) => {
                let _ = tx.try_send(chunk.to_vec());
            }
        }
    }
}

pub type AudioSink = Arc<Mutex<Option<Sink>>>;

pub struct AudioEngine {
    streams: AudioStreams,
    pub mixer: OutputMixer,
    pub out_hz: u32,
    pub blackhole: bool,
    pub sink: AudioSink,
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
        let sink: AudioSink = Arc::new(Mutex::new(None));
        let recorder: Arc<Mutex<Option<Vec<f32>>>> = Arc::new(Mutex::new(None));

        // Mic → passthrough and/or translator, per the router.
        let (mixer, slot, r, rec) = (audio.mixer.clone(), sink.clone(), router.clone(), recorder.clone());
        let (mic_hz, out_hz) = (audio.mic_hz, audio.out_hz);
        tauri::async_runtime::spawn(async move {
            let (Ok(mut to_helper), Ok(mut to_out)) =
                (StreamResampler::new(mic_hz, HELPER_IN_HZ), StreamResampler::new(mic_hz, out_hz))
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
                let (out, tr) = route_mic_block(routing, &block);
                if let Some(o) = out {
                    mixer.push_passthrough(&to_out.process(&o));
                }
                if let Some(g) = tr {
                    chunker.push(&f32_to_i16(&to_helper.process(&g)));
                    let sink = slot.lock().clone();
                    while let Some(c) = chunker.pop_chunk() {
                        if let Some(s) = &sink {
                            s.send(&c);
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
                        AppError::new(ErrorCode::VirtualMicLost, e)
                    }
                    AudioError::Input(e) => AppError::new(ErrorCode::MicFailed, e),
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
            sink,
            recorder,
            mic_hz: audio.mic_hz,
        })
    }

    pub fn stop(self) {
        *self.sink.lock() = None;
        self.streams.stop();
    }
}
