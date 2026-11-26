//! Provider selection at runtime: API keys, backoff, usage, and fallback to local (FR-PRV).

use std::sync::Arc;
use std::time::{Duration, Instant};

use em_core::apple::helper::AppleHelper;
use em_core::error::{AppError, AppResult, ErrorCode};
use em_core::provider::mt::{translate, MtRequest};
use em_core::provider::{Endpoint, Health, ProviderSettings, Stage, Usage, CATALOG, CUSTOM_ID};
use em_core::secrets::SecretStore;
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::commands::publish;
use crate::state::AppState;

/// Cloud translation must answer within this, or Apple Translation takes over (FR-PRV-8).
pub const MT_TIMEOUT: Duration = Duration::from_secs(3);

pub struct ProviderRuntime {
    store: Box<dyn SecretStore>,
    pub health: Mutex<Health>,
    pub usage: Mutex<Usage>,
}

impl ProviderRuntime {
    pub fn new(store: Box<dyn SecretStore>) -> Self {
        Self { store, health: Mutex::new(Health::default()), usage: Mutex::new(Usage::default()) }
    }

    pub fn key(&self, id: &str) -> Option<String> {
        self.store.get(id)
    }

    pub fn set_key(&self, id: &str, key: &str) -> AppResult<()> {
        if key.trim().is_empty() {
            return Err(AppError::new(ErrorCode::ProviderNotConfigured, "empty key"));
        }
        self.store.set(id, key)?;
        self.health.lock().reset(id);
        Ok(())
    }

    pub fn delete_key(&self, id: &str) -> AppResult<()> {
        self.store.delete(id)?;
        self.health.lock().reset(id);
        Ok(())
    }

    /// Endpoint for `id` at `stage` if configured, consented and not backing off.
    pub fn endpoint(&self, ps: &ProviderSettings, id: &str, stage: Stage) -> Option<Endpoint> {
        if id.is_empty() || id == "apple" || id == "local" {
            return None;
        }
        if !self.health.lock().available(id, Instant::now()) {
            return None;
        }
        match ps.endpoint(id, stage, &|i| self.key(i)) {
            Ok(e) => Some(e),
            Err(e) => {
                tracing::info!("provider {id} unavailable: {}", e.detail);
                None
            }
        }
    }
}

/// Pick the secret store: Keychain for signed release builds, an owner-only file for
/// development builds (unsigned rebuilds would trigger a Keychain prompt every time).
pub fn secret_store(app: &AppHandle) -> Box<dyn SecretStore> {
    if cfg!(debug_assertions) {
        let dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir()).join("dev-secrets");
        Box::new(em_core::secrets::FileStore::new(dir))
    } else {
        Box::new(em_core::secrets::KeychainStore)
    }
}

/// Record a cloud failure and show a one-time fallback notice.
pub fn note_failure(app: &AppHandle, ep: &Endpoint, err: &AppError) {
    let state = app.state::<AppState>();
    state.providers.health.lock().record_failure(&ep.id, err, Instant::now());
    let notice = AppError::new(err.code, format!("{}: {}", ep.name, err.detail));
    let changed = {
        let mut rt = state.runtime.lock();
        let changed = rt.provider_notice.as_ref().map(|n| n.code) != Some(err.code);
        rt.provider_notice = Some(notice);
        changed
    };
    if changed {
        publish(app, &state);
    }
}

/// Clear the fallback notice once the provider works again.
pub fn note_success(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    if state.providers.health.lock().record_success(id) {
        state.runtime.lock().provider_notice = None;
        publish(app, &state);
    }
}

/// Translate with the chosen provider, falling back to Apple Translation on any failure.
pub async fn translate_text(
    app: &AppHandle,
    helper: &Arc<AppleHelper>,
    text: &str,
    source: &str,
    target: &str,
    context: &[String],
) -> anyhow::Result<String> {
    let state = app.state::<AppState>();
    let ps = state.settings.lock().providers.clone();
    if let Some(ep) = state.providers.endpoint(&ps, &ps.out_mt, Stage::Mt) {
        let req = MtRequest { text, source, target, formality: ps.formality, context };
        match translate(&ep, &req, MT_TIMEOUT).await {
            Ok(t) => {
                *state.providers.usage.lock().mt_chars.entry(ep.id.clone()).or_default() += text.chars().count() as u64;
                note_success(app, &ep.id);
                return Ok(t);
            }
            Err(e) => {
                tracing::warn!("{} translation failed: {e}", ep.id);
                note_failure(app, &ep, &e);
            }
        }
    }
    helper.translate(&crate::outgoing::with_terminal_period(text), source, target).await
}

/// What the Models screen shows for each provider. Never contains a key, only its mask.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub name: String,
    pub cloud: bool,
    pub stages: Vec<Stage>,
    pub needs_key: bool,
    pub masked_key: Option<String>,
    pub key_url: String,
    pub privacy_url: String,
    pub default_mt_model: String,
    pub default_tts_model: String,
    pub default_tts_voice: String,
    pub default_s2s_model: String,
}

pub fn list(rt: &ProviderRuntime, ps: &ProviderSettings) -> Vec<ProviderView> {
    let mask = |id: &str| rt.key(id).map(|k| em_core::secrets::mask(&k));
    let mut out: Vec<ProviderView> = CATALOG
        .iter()
        .map(|p| ProviderView {
            id: p.id.into(),
            name: p.name.into(),
            cloud: p.kind == em_core::provider::Kind::Cloud,
            stages: p.stages.to_vec(),
            needs_key: p.needs_key,
            masked_key: if p.needs_key { mask(p.id) } else { None },
            key_url: p.key_url.into(),
            privacy_url: p.privacy_url.into(),
            default_mt_model: p.default_mt_model.into(),
            default_tts_model: p.default_tts_model.into(),
            default_tts_voice: p.default_tts_voice.into(),
            default_s2s_model: p.default_s2s_model.into(),
        })
        .collect();
    let c = &ps.custom;
    let local_custom = c.base_url.contains("://localhost") || c.base_url.contains("://127.0.0.1");
    out.push(ProviderView {
        id: CUSTOM_ID.into(),
        name: if c.name.trim().is_empty() { "Custom (OpenAI-compatible)".into() } else { c.name.trim().into() },
        cloud: !local_custom,
        stages: vec![Stage::Mt],
        needs_key: c.needs_key,
        masked_key: mask(CUSTOM_ID),
        key_url: String::new(),
        privacy_url: String::new(),
        default_mt_model: String::new(),
        default_tts_model: String::new(),
        default_tts_voice: String::new(),
        default_s2s_model: String::new(),
    });
    out
}

/// Check a key with the smallest real request for the provider's first stage.
pub async fn test(rt: &ProviderRuntime, ps: &ProviderSettings, id: &str) -> AppResult<()> {
    // Testing is an explicit user action, so it does not require the session consent.
    let mut probe = ps.clone();
    probe.private_mode = false;
    probe.consents.insert(id.to_string(), "test".into());
    let stage = em_core::provider::info(id).and_then(|p| p.stages.first().copied()).unwrap_or(Stage::Mt);
    let stage = if stage == Stage::S2s { Stage::Mt } else { stage };
    let ep = probe.endpoint(id, stage, &|i| rt.key(i))?;
    match stage {
        Stage::Tts => em_core::provider::tts::synthesize(&ep, "Hello.", "en", Duration::from_secs(10), |_| false).await,
        _ => {
            let req = MtRequest { text: "Hello.", source: "en", target: "id", formality: ps.formality, context: &[] };
            translate(&ep, &req, Duration::from_secs(10)).await.map(|_| ())
        }
    }
}
