//! AI providers for each pipeline stage, local or cloud (FR-PRV).
//!
//! Every provider is treated the same (FR-PRV-17): the catalog describes what it
//! can do, the user picks one per stage, and the app falls back to the local
//! provider whenever a cloud call fails (FR-PRV-8).

pub mod http;
pub mod live;
pub mod mt;
pub mod tts;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Stt,
    Mt,
    Tts,
    S2s,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Local,
    Cloud,
}

/// Wire protocol, so several catalog entries can share one adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Api {
    Apple,
    Qwen3,
    OpenAiCompatible,
    Gemini,
    DeepL,
    ElevenLabs,
}

/// One catalog entry. Model names are defaults the user can change, not hardcoded behavior.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub api: Api,
    pub stages: &'static [Stage],
    pub needs_key: bool,
    pub base_url: &'static str,
    /// Hosts this provider may contact (NFR-S10). Empty for local providers on 127.0.0.1/localhost.
    pub hosts: &'static [&'static str],
    pub default_mt_model: &'static str,
    pub default_tts_model: &'static str,
    pub default_tts_voice: &'static str,
    pub default_s2s_model: &'static str,
    pub key_url: &'static str,
    pub privacy_url: &'static str,
}

const NONE: &str = "";

pub const CATALOG: &[ProviderInfo] = &[
    ProviderInfo {
        id: "apple",
        name: "Apple (on-device)",
        kind: Kind::Local,
        api: Api::Apple,
        stages: &[Stage::Stt, Stage::Mt, Stage::Tts],
        needs_key: false,
        base_url: NONE,
        hosts: &[],
        default_mt_model: NONE,
        default_tts_model: NONE,
        default_tts_voice: NONE,
        default_s2s_model: NONE,
        key_url: NONE,
        privacy_url: NONE,
    },
    ProviderInfo {
        id: "ollama",
        name: "Ollama / LM Studio (local LLM)",
        kind: Kind::Local,
        api: Api::OpenAiCompatible,
        stages: &[Stage::Mt],
        needs_key: false,
        base_url: "http://localhost:11434/v1",
        hosts: &["localhost", "127.0.0.1"],
        default_mt_model: "llama3.2",
        default_tts_model: NONE,
        default_tts_voice: NONE,
        default_s2s_model: NONE,
        key_url: "https://ollama.com/download",
        privacy_url: NONE,
    },
    ProviderInfo {
        id: "gemini",
        name: "Google Gemini",
        kind: Kind::Cloud,
        api: Api::Gemini,
        stages: &[Stage::Mt, Stage::Tts, Stage::S2s],
        needs_key: true,
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        hosts: &["generativelanguage.googleapis.com"],
        default_mt_model: "gemini-3.5-flash",
        default_tts_model: "gemini-3.8-flash-tts",
        default_tts_voice: "Kore",
        default_s2s_model: live::DEFAULT_LIVE_MODEL,
        key_url: "https://aistudio.google.com/apikey",
        privacy_url: "https://ai.google.dev/gemini-api/terms",
    },
    ProviderInfo {
        id: "openai",
        name: "OpenAI",
        kind: Kind::Cloud,
        api: Api::OpenAiCompatible,
        stages: &[Stage::Mt, Stage::Tts],
        needs_key: true,
        base_url: "https://api.openai.com/v1",
        hosts: &["api.openai.com"],
        default_mt_model: "gpt-4o-mini",
        default_tts_model: "gpt-4o-mini-tts",
        default_tts_voice: "alloy",
        default_s2s_model: NONE,
        key_url: "https://platform.openai.com/api-keys",
        privacy_url: "https://openai.com/policies/privacy-policy",
    },
    ProviderInfo {
        id: "deepl",
        name: "DeepL",
        kind: Kind::Cloud,
        api: Api::DeepL,
        stages: &[Stage::Mt],
        needs_key: true,
        base_url: "https://api.deepl.com",
        hosts: &["api.deepl.com", "api-free.deepl.com"],
        default_mt_model: NONE,
        default_tts_model: NONE,
        default_tts_voice: NONE,
        default_s2s_model: NONE,
        key_url: "https://www.deepl.com/your-account/keys",
        privacy_url: "https://www.deepl.com/privacy",
    },
    ProviderInfo {
        id: "elevenlabs",
        name: "ElevenLabs",
        kind: Kind::Cloud,
        api: Api::ElevenLabs,
        stages: &[Stage::Tts],
        needs_key: true,
        base_url: "https://api.elevenlabs.io/v1",
        hosts: &["api.elevenlabs.io"],
        default_mt_model: NONE,
        default_tts_model: "eleven_flash_v2_5",
        default_tts_voice: "21m00Tcm4TlvDq8ikWAM",
        default_s2s_model: NONE,
        key_url: "https://elevenlabs.io/app/settings/api-keys",
        privacy_url: "https://elevenlabs.io/privacy-policy",
    },
];

/// The user-defined OpenAI-compatible endpoint (FR-PRV-19).
pub const CUSTOM_ID: &str = "custom";

pub fn info(id: &str) -> Option<&'static ProviderInfo> {
    CATALOG.iter().find(|p| p.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Formality {
    Normal,
    #[default]
    Polite,
    VeryPolite,
}

/// Per-provider overrides; empty strings mean "use the catalog default".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderOverrides {
    pub mt_model: String,
    pub tts_model: String,
    pub tts_voice: String,
    pub s2s_model: String,
    /// Only honoured for local providers and the custom endpoint.
    pub base_url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomProvider {
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub needs_key: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderSettings {
    /// UI preset label: "offline", "balanced", "cloudLive" or "custom".
    pub profile: String,
    /// Outgoing translation provider id ("apple" = Apple Translation).
    pub out_mt: String,
    /// Outgoing speech: "local" (system voice or my cloned voice) or a cloud TTS id.
    pub out_tts: String,
    /// Speech-to-speech provider replacing dictation + translation + speech, or "" for none.
    pub out_s2s: String,
    pub overrides: BTreeMap<String, ProviderOverrides>,
    pub custom: CustomProvider,
    pub formality: Formality,
    /// Previous utterances given to LLM translators as context (FR-PRV-12).
    pub context_utterances: u8,
    /// Provider id → when the user agreed to send data to it (RFC 3339, FR-PRV-6).
    pub consents: BTreeMap<String, String>,
    /// Force every stage to local providers (FR-PRV-14).
    pub private_mode: bool,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            profile: "offline".into(),
            out_mt: "apple".into(),
            out_tts: "local".into(),
            out_s2s: String::new(),
            overrides: BTreeMap::new(),
            custom: CustomProvider::default(),
            formality: Formality::Polite,
            context_utterances: 3,
            consents: BTreeMap::new(),
            private_mode: false,
        }
    }
}

/// A resolved, ready-to-call provider configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub api: Api,
    pub base_url: String,
    pub allowed_hosts: Vec<String>,
    pub key: Option<String>,
    pub mt_model: String,
    pub tts_model: String,
    pub tts_voice: String,
    pub s2s_model: String,
}

fn pick(over: &str, default: &str) -> String {
    if over.trim().is_empty() { default } else { over.trim() }.to_string()
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = host.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

impl ProviderSettings {
    fn is_cloud(&self, id: &str) -> bool {
        match id {
            CUSTOM_ID => !matches!(host_of(&self.custom.base_url).as_deref(), Some("localhost") | Some("127.0.0.1")),
            _ => info(id).is_some_and(|p| p.kind == Kind::Cloud),
        }
    }

    /// Resolve a provider for `stage`, or `Err` with why it cannot be used.
    /// `key` looks up the saved API key.
    pub fn endpoint(&self, id: &str, stage: Stage, key: &dyn Fn(&str) -> Option<String>) -> Result<Endpoint, AppError> {
        let not_cfg = |why: &str| Err(AppError::new(ErrorCode::ProviderNotConfigured, format!("{id}: {why}")));
        if self.private_mode && (self.is_cloud(id) || id == CUSTOM_ID) {
            return not_cfg("private mode");
        }
        if self.is_cloud(id) && !self.consents.contains_key(id) {
            return not_cfg("no consent");
        }
        let over = self.overrides.get(id).cloned().unwrap_or_default();
        if id == CUSTOM_ID {
            let c = &self.custom;
            let Some(host) = host_of(&c.base_url) else { return not_cfg("base URL") };
            if c.model.trim().is_empty() {
                return not_cfg("model");
            }
            let key = key(id);
            if c.needs_key && key.is_none() {
                return not_cfg("API key");
            }
            return Ok(Endpoint {
                id: id.into(),
                name: if c.name.trim().is_empty() { "Custom".into() } else { c.name.trim().into() },
                api: Api::OpenAiCompatible,
                base_url: c.base_url.trim().trim_end_matches('/').into(),
                allowed_hosts: vec![host],
                key,
                mt_model: c.model.trim().into(),
                tts_model: String::new(),
                tts_voice: String::new(),
                s2s_model: String::new(),
            });
        }
        let Some(p) = info(id) else { return not_cfg("unknown provider") };
        if !p.stages.contains(&stage) {
            return not_cfg("stage not supported");
        }
        let key = key(id);
        if p.needs_key && key.is_none() {
            return not_cfg("API key");
        }
        let base_url = if p.kind == Kind::Local { pick(&over.base_url, p.base_url) } else { p.base_url.to_string() };
        let mut allowed_hosts: Vec<String> = p.hosts.iter().map(|h| h.to_string()).collect();
        if p.kind == Kind::Local {
            allowed_hosts.extend(host_of(&base_url));
        }
        Ok(Endpoint {
            id: id.into(),
            name: p.name.into(),
            api: p.api,
            base_url,
            allowed_hosts,
            key,
            mt_model: pick(&over.mt_model, p.default_mt_model),
            tts_model: pick(&over.tts_model, p.default_tts_model),
            tts_voice: pick(&over.tts_voice, p.default_tts_voice),
            s2s_model: pick(&over.s2s_model, p.default_s2s_model),
        })
    }

    /// True when any outgoing stage would send data to a cloud provider right now.
    pub fn uses_cloud(&self) -> bool {
        !self.private_mode
            && [self.out_mt.as_str(), self.out_tts.as_str(), self.out_s2s.as_str()]
                .iter()
                .any(|id| !id.is_empty() && self.is_cloud(id) && self.consents.contains_key(*id))
    }
}

/// Backoff after failures (FR-PRV-8): 5 s, 15 s, then 60 s; auth errors wait for a new key.
#[derive(Debug, Default)]
pub struct Health {
    failures: BTreeMap<String, (u32, Option<Instant>)>,
}

impl Health {
    pub fn available(&self, id: &str, now: Instant) -> bool {
        match self.failures.get(id) {
            None => true,
            Some((_, None)) => false,
            Some((_, Some(at))) => now >= *at,
        }
    }

    pub fn record_failure(&mut self, id: &str, err: &AppError, now: Instant) {
        let e = self.failures.entry(id.to_string()).or_insert((0, Some(now)));
        e.0 += 1;
        e.1 = if err.code == ErrorCode::ProviderAuth || err.code == ErrorCode::ProviderNotConfigured {
            None
        } else {
            Some(
                now + [Duration::from_secs(5), Duration::from_secs(15), Duration::from_secs(60)]
                    [(e.0 as usize - 1).min(2)],
            )
        };
    }

    /// True when the provider had failed before (so the UI can clear its notice).
    pub fn record_success(&mut self, id: &str) -> bool {
        self.failures.remove(id).is_some()
    }

    /// A new key or setting: try again right away.
    pub fn reset(&mut self, id: &str) {
        self.failures.remove(id);
    }
}

/// Characters sent per provider and stage in this session (FR-PRV-10).
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub mt_chars: BTreeMap<String, u64>,
    pub tts_chars: BTreeMap<String, u64>,
    pub s2s_seconds: BTreeMap<String, f64>,
}

pub fn lang_name(code: &str) -> &'static str {
    match code {
        "id" => "Indonesian",
        "ja" => "Japanese",
        "en" => "English",
        "ko" => "Korean",
        "zh" => "Chinese",
        _ => "the target language",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(id: &str) -> Option<String> {
        (id == "gemini" || id == "custom").then(|| "k".repeat(20))
    }

    fn with_consent(ids: &[&str]) -> ProviderSettings {
        let mut s = ProviderSettings::default();
        for id in ids {
            s.consents.insert(id.to_string(), "2026-11-26T00:00:00Z".into());
        }
        s
    }

    #[test]
    fn catalog_ids_are_unique_and_cloud_hosts_are_https() {
        let mut ids: Vec<_> = CATALOG.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
        for p in CATALOG.iter().filter(|p| p.kind == Kind::Cloud) {
            assert!(p.base_url.starts_with("https://"), "{}", p.id);
            assert!(p.hosts.contains(&host_of(p.base_url).unwrap().as_str()), "{}", p.id);
            assert!(!p.privacy_url.is_empty() && !p.key_url.is_empty(), "{}", p.id);
        }
    }

    #[test]
    fn default_is_fully_local() {
        let s = ProviderSettings::default();
        assert_eq!((s.out_mt.as_str(), s.out_tts.as_str(), s.out_s2s.as_str()), ("apple", "local", ""));
        assert!(!s.uses_cloud());
    }

    #[test]
    fn cloud_needs_consent_and_key() {
        let none = ProviderSettings::default();
        assert_eq!(none.endpoint("gemini", Stage::Mt, &keys).unwrap_err().code, ErrorCode::ProviderNotConfigured);
        let s = with_consent(&["gemini", "openai"]);
        let e = s.endpoint("gemini", Stage::Mt, &keys).unwrap();
        assert_eq!(e.mt_model, "gemini-3.5-flash");
        assert_eq!(e.allowed_hosts, vec!["generativelanguage.googleapis.com"]);
        assert!(s.endpoint("openai", Stage::Mt, &keys).unwrap_err().detail.contains("API key"));
        assert!(s.endpoint("gemini", Stage::Stt, &keys).is_err(), "stage not in catalog");
    }

    #[test]
    fn private_mode_blocks_every_cloud_provider() {
        let mut s = with_consent(&["gemini", "custom"]);
        s.out_mt = "gemini".into();
        s.custom = CustomProvider {
            name: "Mine".into(),
            base_url: "https://llm.example.com/v1".into(),
            model: "m".into(),
            needs_key: false,
        };
        assert!(s.uses_cloud());
        s.private_mode = true;
        assert!(!s.uses_cloud());
        assert!(s.endpoint("gemini", Stage::Mt, &keys).is_err());
        assert!(s.endpoint("custom", Stage::Mt, &keys).is_err());
        assert!(s.endpoint("ollama", Stage::Mt, &keys).is_ok(), "local LLM stays usable");
    }

    #[test]
    fn cloud_base_url_cannot_be_overridden() {
        let mut s = with_consent(&["gemini"]);
        s.overrides.insert(
            "gemini".into(),
            ProviderOverrides {
                base_url: "https://evil.example".into(),
                mt_model: "gemini-x".into(),
                ..Default::default()
            },
        );
        let e = s.endpoint("gemini", Stage::Mt, &keys).unwrap();
        assert_eq!(e.base_url, "https://generativelanguage.googleapis.com/v1beta");
        assert_eq!(e.mt_model, "gemini-x");
    }

    #[test]
    fn local_and_custom_endpoints_allow_only_their_own_host() {
        let mut s = ProviderSettings::default();
        s.overrides.insert(
            "ollama".into(),
            ProviderOverrides { base_url: "http://127.0.0.1:1234/v1".into(), ..Default::default() },
        );
        let e = s.endpoint("ollama", Stage::Mt, &keys).unwrap();
        assert!(e.allowed_hosts.contains(&"127.0.0.1".to_string()));
        s.custom = CustomProvider {
            name: "".into(),
            base_url: "https://user:pw@llm.example.com:8443/v1/".into(),
            model: "m".into(),
            needs_key: true,
        };
        assert!(s.endpoint("custom", Stage::Mt, &keys).is_err(), "remote custom endpoint needs consent");
        s.consents.insert("custom".into(), "now".into());
        let c = s.endpoint("custom", Stage::Mt, &keys).unwrap();
        assert_eq!(c.allowed_hosts, vec!["llm.example.com"]);
        assert_eq!(c.base_url, "https://user:pw@llm.example.com:8443/v1");
    }

    #[test]
    fn health_backs_off_and_auth_waits_for_new_key() {
        let mut h = Health::default();
        let t0 = Instant::now();
        let net = AppError::code(ErrorCode::ProviderNetwork);
        h.record_failure("gemini", &net, t0);
        assert!(!h.available("gemini", t0 + Duration::from_secs(4)));
        assert!(h.available("gemini", t0 + Duration::from_secs(5)));
        h.record_failure("gemini", &net, t0);
        assert!(!h.available("gemini", t0 + Duration::from_secs(14)));
        h.record_failure("gemini", &net, t0);
        h.record_failure("gemini", &net, t0);
        assert!(!h.available("gemini", t0 + Duration::from_secs(59)));
        assert!(h.record_success("gemini"));
        assert!(h.available("gemini", t0));
        h.record_failure("openai", &AppError::code(ErrorCode::ProviderAuth), t0);
        assert!(!h.available("openai", t0 + Duration::from_secs(3600)));
        h.reset("openai");
        assert!(h.available("openai", t0));
    }
}
