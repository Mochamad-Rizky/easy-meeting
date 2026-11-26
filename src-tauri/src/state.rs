//! Shared application state.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use em_core::apple::helper::AppleHelper;
use em_core::router::{OutgoingMode, OutgoingRouter};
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
        reason: String,
    },
}

/// Runtime facts shown in the UI.
#[derive(Debug, Clone, Default)]
pub struct RuntimeStatus {
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    pub last_error: Option<String>,
}

pub struct AppState {
    pub runtime: Mutex<RuntimeStatus>,
    pub router: Arc<Mutex<OutgoingRouter>>,
    pub session: tokio::sync::Mutex<Option<crate::outgoing::OutgoingSession>>,
    /// Persistent audio (mic + BlackHole); outlives sessions for passthrough.
    pub engine: Mutex<Option<crate::engine::AudioEngine>>,
    /// Apple helper of the running session.
    pub helper: Mutex<Option<Arc<AppleHelper>>>,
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
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            runtime: Mutex::new(RuntimeStatus::default()),
            router: Arc::new(Mutex::new(OutgoingRouter {
                mode: OutgoingMode::Voice,
                muted: false,
                my_lang: "id".into(),
                their_lang: "ja".into(),
                blackhole_available: false,
                session_active: false,
            })),
            session: tokio::sync::Mutex::new(None),
            engine: Mutex::new(None),
            helper: Mutex::new(None),
            cancel_epoch: AtomicU64::new(0),
            system_speech: Mutex::new(HashSet::new()),
            voice: Mutex::new(crate::voice::VoiceRuntime::default()),
            clone_queue: Mutex::new(None),
            pace: Mutex::new(em_core::apple::protocol::Pace::default()),
        }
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

    /// Stop translated speech now: queued clone sentences, system voice, buffered
    /// audio, and translations still in flight.
    pub fn cancel_translation(&self) {
        self.cancel_epoch.fetch_add(1, Ordering::SeqCst);
        if let Some(q) = self.clone_queue.lock().as_ref() {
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
        let probe = crate::audio_io::probe();
        self.apply_probe(&probe);
        let mut slot = self.engine.lock();
        let stale = slot.as_ref().is_some_and(|e| !e.blackhole && probe.blackhole_found);
        if stale {
            if let Some(old) = slot.take() {
                old.stop();
            }
        }
        if slot.is_none() {
            *slot = Some(crate::engine::AudioEngine::start(app.clone(), self.router.clone())?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_bumps_epoch_and_clears_system_speech() {
        let s = AppState::new();
        s.system_speech.lock().insert(5);
        let before = s.cancel_epoch.load(Ordering::SeqCst);
        s.cancel_translation();
        assert_eq!(s.cancel_epoch.load(Ordering::SeqCst), before + 1);
        assert!(s.system_speech.lock().is_empty());
    }
}
