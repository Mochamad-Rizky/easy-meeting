//! Shared application state.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use em_core::apple::helper::AppleHelper;
use em_core::error::AppError;
use em_core::router::OutgoingRouter;
use em_core::settings::Settings;
use parking_lot::Mutex;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SessionState {
    #[default]
    Idle,
    Connecting,
    Live,
    Failed {
        error: AppError,
    },
}

/// Runtime facts shown in the UI.
#[derive(Debug, Clone, Default)]
pub struct RuntimeStatus {
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    pub last_error: Option<AppError>,
    /// Unix ms when the running session went live (for the session timer).
    pub session_started_ms: Option<u64>,
    /// A cloud provider failed and a local one took over (FR-PRV-8); cleared on recovery.
    pub provider_notice: Option<AppError>,
    /// Name of the speech-to-speech provider driving the running session, if any.
    pub live_provider: Option<String>,
    /// Participants' subtitles (FR-IN).
    pub subtitles: em_core::incoming::SubtitleState,
    /// Download progress of the user's dictation model, while it downloads.
    pub dictation_download: Option<u8>,
}

pub struct AppState {
    pub runtime: Mutex<RuntimeStatus>,
    pub router: Arc<Mutex<OutgoingRouter>>,
    pub session: tokio::sync::Mutex<Option<crate::outgoing::OutgoingSession>>,
    /// Persistent audio (mic + BlackHole); outlives sessions for passthrough.
    pub engine: Mutex<Option<crate::engine::AudioEngine>>,
    /// Apple helper of the running session.
    pub helper: Mutex<Option<Arc<AppleHelper>>>,
    /// Sequence number of status snapshots sent to the UI.
    pub status_seq: AtomicU64,
    /// Bumped on cancel: translations started before it are never spoken.
    pub cancel_epoch: AtomicU64,
    /// System-voice requests whose audio may still play.
    pub system_speech: Mutex<HashSet<u64>>,
    /// Voice-clone engine and the user's chosen voice source.
    pub voice: Mutex<crate::voice::VoiceRuntime>,
    /// Clone speech queue of the running session.
    pub clone_queue: Mutex<Option<em_core::voice::queue::CloneQueue>>,
    /// Phrase-by-phrase (live) or whole sentences.
    pub pace: Mutex<em_core::apple::protocol::Pace>,
    /// Persisted user settings and where they live (None in tests: never written).
    pub settings: Mutex<Settings>,
    settings_path: Option<std::path::PathBuf>,
    /// API keys, provider health and usage.
    pub providers: crate::providers::ProviderRuntime,
    /// Per-utterance latency of the running session (FR-MET).
    pub latency: Mutex<em_core::metrics::Latency>,
    /// When the utterance now being spoken became final; cleared at its first audio.
    pub awaiting_audio: Mutex<Option<std::time::Instant>>,
    /// Cloud TTS queue of the running session.
    pub tts_queue: Mutex<Option<em_core::provider::tts::TtsQueue>>,
}

impl AppState {
    pub fn new(
        settings: Settings,
        settings_path: Option<std::path::PathBuf>,
        secrets: Box<dyn em_core::secrets::SecretStore>,
    ) -> Self {
        Self {
            runtime: Mutex::new(RuntimeStatus::default()),
            router: Arc::new(Mutex::new(OutgoingRouter {
                mode: settings.mode,
                muted: false,
                my_lang: settings.my_lang.clone(),
                their_lang: settings.their_lang.clone(),
                blackhole_available: false,
                session_active: false,
                passthrough_when_idle: settings.passthrough_when_idle,
                talk_mode: settings.talk_mode,
                talking: false,
            })),
            session: tokio::sync::Mutex::new(None),
            engine: Mutex::new(None),
            helper: Mutex::new(None),
            cancel_epoch: AtomicU64::new(0),
            status_seq: AtomicU64::new(0),
            system_speech: Mutex::new(HashSet::new()),
            voice: Mutex::new(crate::voice::VoiceRuntime::new(settings.voice_source, settings.voice_model.clone())),
            clone_queue: Mutex::new(None),
            pace: Mutex::new(settings.pace),
            settings: Mutex::new(settings),
            settings_path,
            providers: crate::providers::ProviderRuntime::new(secrets),
            tts_queue: Mutex::new(None),
            latency: Mutex::new(Default::default()),
            awaiting_audio: Mutex::new(None),
        }
    }

    /// Change settings and write them to disk (best effort; failures are logged).
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Settings {
        let snapshot = {
            let mut s = self.settings.lock();
            f(&mut s);
            *s = s.clone().normalize();
            s.clone()
        };
        if let Some(path) = &self.settings_path {
            if let Err(e) = em_core::settings::save(path, &snapshot) {
                tracing::warn!("saving settings failed: {e}");
            }
        }
        snapshot
    }

    /// Refresh device facts shown in the UI and used by the router.
    pub fn apply_probe(&self, p: &crate::audio_io::DeviceProbe) {
        {
            let mut rt = self.runtime.lock();
            rt.blackhole_found = p.blackhole_found;
            rt.input_device = p.input_device.clone();
            rt.speaker_warning = p.speaker_warning;
        }
        self.router.lock().blackhole_available = p.blackhole_found;
    }

    /// Called whenever translated audio reaches the mixer: closes the latency span.
    pub fn first_audio(&self) {
        if let Some(t0) = self.awaiting_audio.lock().take() {
            let ms = t0.elapsed().as_millis().min(u32::MAX as u128) as u32;
            self.latency.lock().record(em_core::metrics::Span::FinalToAudio, ms);
        }
    }

    /// Stop translated speech now: queued clone sentences, system voice, buffered
    /// audio, and translations still in flight.
    pub fn cancel_translation(&self) {
        self.cancel_epoch.fetch_add(1, Ordering::SeqCst);
        self.awaiting_audio.lock().take();
        if let Some(q) = self.clone_queue.lock().as_ref() {
            q.cancel();
        }
        if let Some(q) = self.tts_queue.lock().as_ref() {
            q.cancel();
        }
        self.system_speech.lock().clear();
        if let Some(h) = self.helper.lock().as_ref() {
            h.cancel_speak();
        }
        if let Some(e) = self.engine.lock().as_ref() {
            e.mixer.cancel_translation();
        }
    }

    /// Start the audio engine if needed, or restart it when BlackHole appeared since.
    pub fn ensure_engine(&self, app: &tauri::AppHandle) -> anyhow::Result<()> {
        // An engine whose virtual-mic stream was lost (or that started before BlackHole was
        // installed) is reopened when BlackHole is present again.
        let lost = !self.router.lock().blackhole_available;
        let probe = crate::audio_io::probe();
        self.apply_probe(&probe);
        let mut slot = self.engine.lock();
        let stale = slot.as_ref().is_some_and(|e| (!e.blackhole || lost) && probe.blackhole_found);
        if stale {
            if let Some(old) = slot.take() {
                old.stop();
            }
        }
        if slot.is_none() {
            let engine = crate::engine::AudioEngine::start(app.clone(), self.router.clone())?;
            engine.mixer.set_monitor_gain(self.settings.lock().monitor_volume);
            *slot = Some(engine);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> Box<dyn em_core::secrets::SecretStore> {
        Box::new(em_core::secrets::FileStore::new(
            std::env::temp_dir().join(format!("em-state-{}", std::process::id())),
        ))
    }

    #[test]
    fn cancel_bumps_epoch_and_clears_system_speech() {
        let s = AppState::new(Settings::default(), None, test_store());
        s.system_speech.lock().insert(5);
        let before = s.cancel_epoch.load(Ordering::SeqCst);
        s.cancel_translation();
        assert_eq!(s.cancel_epoch.load(Ordering::SeqCst), before + 1);
        assert!(s.system_speech.lock().is_empty());
    }

    #[test]
    fn starts_from_saved_settings() {
        let saved = Settings {
            their_lang: "en".into(),
            mode: em_core::router::OutgoingMode::Text,
            pace: em_core::apple::protocol::Pace::Sentence,
            voice_source: crate::voice::VoiceSource::Clone,
            passthrough_when_idle: false,
            ..Default::default()
        };
        let s = AppState::new(saved, None, test_store());
        let r = s.router.lock();
        assert_eq!(r.their_lang, "en");
        assert_eq!(r.mode, em_core::router::OutgoingMode::Text);
        assert!(!r.passthrough_when_idle);
        assert_eq!(*s.pace.lock(), em_core::apple::protocol::Pace::Sentence);
        assert_eq!(s.voice.lock().source, crate::voice::VoiceSource::Clone);
    }

    #[test]
    fn update_settings_normalizes() {
        let s = AppState::new(Settings::default(), None, test_store());
        let out = s.update_settings(|x| x.overlay.lines = 9);
        assert_eq!(out.overlay.lines, 5);
        assert_eq!(s.settings.lock().overlay.lines, 5);
    }
}
