//! Shared application state.

use std::sync::Arc;

use em_core::router::{OutgoingMode, OutgoingRouter};
use em_core::secrets::SecretStore;
use parking_lot::Mutex;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SessionState {
    #[default]
    Idle,
    Connecting,
    Live,
    Reconnecting { attempt: u32 },
    Failed { reason: String },
}

/// Non-secret runtime facts shown in the UI.
#[derive(Debug, Clone, Default)]
pub struct RuntimeStatus {
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    pub last_error: Option<String>,
}

/// Reads the underlying store once, then serves from memory (status is
/// published often; the key only changes through this app).
pub struct CachedSecret {
    inner: Box<dyn SecretStore>,
    cache: Mutex<Option<Option<String>>>,
}

impl CachedSecret {
    pub fn new(inner: Box<dyn SecretStore>) -> Self {
        Self { inner, cache: Mutex::new(None) }
    }
}

impl SecretStore for CachedSecret {
    fn get(&self) -> anyhow::Result<Option<String>> {
        let mut c = self.cache.lock();
        if let Some(v) = c.as_ref() {
            return Ok(v.clone());
        }
        let v = self.inner.get()?;
        *c = Some(v.clone());
        Ok(v)
    }
    fn set(&self, value: &str) -> anyhow::Result<()> {
        self.inner.set(value)?;
        *self.cache.lock() = Some(Some(value.to_string()));
        Ok(())
    }
    fn delete(&self) -> anyhow::Result<()> {
        self.inner.delete()?;
        *self.cache.lock() = Some(None);
        Ok(())
    }
}

pub struct AppState {
    pub secret: CachedSecret,
    pub runtime: Mutex<RuntimeStatus>,
    pub router: Arc<Mutex<OutgoingRouter>>,
    pub session: tokio::sync::Mutex<Option<crate::outgoing::OutgoingSession>>,
    /// Persistent audio (mic + BlackHole); outlives sessions for passthrough.
    pub engine: Mutex<Option<crate::engine::AudioEngine>>,
    /// Drops the rest of a cancelled translated utterance.
    pub gate: Arc<em_core::playback::PlaybackGate>,
    /// Voice-clone engine and the user's chosen voice source.
    pub voice: Mutex<crate::voice::VoiceRuntime>,
    /// Clone speech queue of the running session.
    pub clone_queue: Mutex<Option<em_core::voice::queue::CloneQueue>>,
}

impl AppState {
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

    /// Stop translated audio now and drop the rest of the utterance still streaming in.
    pub fn cancel_translation(&self) {
        self.gate.cancel(std::time::Instant::now());
        if let Some(q) = self.clone_queue.lock().as_ref() {
            q.cancel();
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

    pub fn new(secret: Box<dyn SecretStore>) -> Self {
        Self {
            secret: CachedSecret::new(secret),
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
            gate: Arc::new(em_core::playback::PlaybackGate::default()),
            voice: Mutex::new(crate::voice::VoiceRuntime::default()),
            clone_queue: Mutex::new(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::secrets::{MemorySecret, SecretStore};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Counting(Arc<AtomicUsize>, MemorySecret);
    impl SecretStore for Counting {
        fn get(&self) -> anyhow::Result<Option<String>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1.get()
        }
        fn set(&self, v: &str) -> anyhow::Result<()> { self.1.set(v) }
        fn delete(&self) -> anyhow::Result<()> { self.1.delete() }
    }

    #[test]
    fn cached_secret_reads_inner_once() {
        let n = Arc::new(AtomicUsize::new(0));
        let c = CachedSecret::new(Box::new(Counting(n.clone(), MemorySecret::default())));
        assert_eq!(c.get().unwrap(), None);
        assert_eq!(c.get().unwrap(), None);
        assert_eq!(n.load(Ordering::SeqCst), 1);
        c.set("abc").unwrap();
        assert_eq!(c.get().unwrap().as_deref(), Some("abc"));
        c.delete().unwrap();
        assert_eq!(c.get().unwrap(), None);
        assert_eq!(n.load(Ordering::SeqCst), 1);
    }
}
