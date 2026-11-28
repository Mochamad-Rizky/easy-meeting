//! User settings persisted as one versioned JSON file (FR-SET-1, FR-SES-7).
//!
//! Unknown or missing fields fall back to defaults, so older files keep loading.
//! A file that cannot be parsed is moved aside (never deleted) and defaults are used.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apple::protocol::Pace;
use crate::router::OutgoingMode;
use crate::voice::VoiceSource;

pub const SETTINGS_VERSION: u32 = 1;
pub const FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub my_lang: String,
    pub their_lang: String,
    /// Language the quick toggle (⌃⌥L) switches to and from.
    pub secondary_lang: String,
    pub mode: OutgoingMode,
    pub pace: Pace,
    pub voice_source: VoiceSource,
    /// Hugging Face id of the voice-clone model the engine loads (see `voice::models::CATALOG`).
    pub voice_model: String,
    /// Forward the mic to the virtual mic while no session runs (FR-OUT-8).
    pub passthrough_when_idle: bool,
    /// Hear translated speech on your own output device too, 0–1 (0 = off, FR-OUT-13).
    pub monitor_volume: f32,
    /// Always listening, or push-to-talk for noisy rooms.
    pub talk_mode: crate::router::TalkMode,
    /// "auto", "id" or "en".
    pub ui_language: String,
    pub overlay: OverlaySettings,
    /// Action id → accelerator ("Control+Alt+M"); empty string disables the hotkey.
    pub hotkeys: BTreeMap<String, String>,
    /// When the user agreed to the voice-clone rules (FR-VOI-5), RFC 3339.
    pub clone_consent_at: Option<String>,
    pub onboarding_done: bool,
    /// Which provider runs each stage, consents, and per-provider options (FR-PRV).
    pub providers: crate::provider::ProviderSettings,
    /// Live subtitles of what participants say (FR-IN).
    pub subtitles: crate::incoming::SubtitleSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlaySettings {
    /// "s" | "m" | "l" | "xl"
    pub text_size: String,
    /// Background opacity, 0.4–0.9.
    pub opacity: f32,
    /// Utterances shown, 1–5.
    pub lines: u8,
    pub show_original: bool,
    pub show_latency: bool,
    pub hide_from_screen_share: bool,
    pub click_through: bool,
    pub show_on_session_start: bool,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            text_size: "m".into(),
            opacity: 0.72,
            lines: 2,
            show_original: true,
            show_latency: false,
            hide_from_screen_share: true,
            click_through: false,
            show_on_session_start: true,
        }
    }
}

pub fn default_hotkeys() -> BTreeMap<String, String> {
    [
        ("modeOriginal", "Control+Alt+1"),
        ("modeText", "Control+Alt+2"),
        ("modeVoice", "Control+Alt+3"),
        ("toggleMute", "Control+Alt+M"),
        ("cancelSpeech", "Control+Alt+X"),
        ("toggleMyLang", "Control+Alt+L"),
        ("toggleOverlay", "Control+Alt+H"),
        ("toggleClickThrough", "Control+Alt+O"),
        ("toggleSession", "Control+Alt+S"),
        ("togglePrivate", "Control+Alt+P"),
        ("toggleTalk", "Control+Alt+Space"),
    ]
    .into_iter()
    .map(|(a, k)| (a.to_string(), k.to_string()))
    .collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            my_lang: "id".into(),
            their_lang: "ja".into(),
            secondary_lang: "en".into(),
            mode: OutgoingMode::Voice,
            pace: Pace::Live,
            voice_source: VoiceSource::System,
            voice_model: crate::voice::models::DEFAULT_MODEL.into(),
            passthrough_when_idle: true,
            monitor_volume: 0.0,
            talk_mode: Default::default(),
            ui_language: "auto".into(),
            overlay: OverlaySettings::default(),
            hotkeys: default_hotkeys(),
            clone_consent_at: None,
            onboarding_done: false,
            providers: Default::default(),
            subtitles: Default::default(),
        }
    }
}

impl Settings {
    /// Clamp values a hand-edited or older file may have out of range, and add
    /// hotkeys introduced after the file was written.
    pub fn normalize(mut self) -> Self {
        self.version = SETTINGS_VERSION;
        let o = &mut self.overlay;
        o.opacity = if o.opacity.is_finite() { o.opacity.clamp(0.4, 0.9) } else { 0.72 };
        o.lines = o.lines.clamp(1, 5);
        self.monitor_volume = if self.monitor_volume.is_finite() { self.monitor_volume.clamp(0.0, 1.0) } else { 0.0 };
        self.providers.context_utterances = self.providers.context_utterances.min(10);
        if self.providers.out_mt.is_empty() {
            self.providers.out_mt = "apple".into();
        }
        if self.providers.out_tts.is_empty() {
            self.providers.out_tts = "local".into();
        }
        if !["s", "m", "l", "xl"].contains(&o.text_size.as_str()) {
            o.text_size = "m".into();
        }
        if crate::voice::models::find(&self.voice_model).is_none() {
            self.voice_model = crate::voice::models::DEFAULT_MODEL.into();
        }
        if !["auto", "id", "en"].contains(&self.ui_language.as_str()) {
            self.ui_language = "auto".into();
        }
        for (action, key) in default_hotkeys() {
            self.hotkeys.entry(action).or_insert(key);
        }
        self
    }
}

/// What happened while loading, for the log and a one-time UI notice.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadOutcome {
    Loaded,
    Missing,
    /// The file was unreadable; it was moved to this path.
    Recovered(PathBuf),
}

pub fn load(path: &Path) -> (Settings, LoadOutcome) {
    let raw = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return (Settings::default(), LoadOutcome::Missing),
    };
    match serde_json::from_str::<Settings>(&raw) {
        Ok(s) => (s.normalize(), LoadOutcome::Loaded),
        Err(e) => {
            tracing::warn!("settings unreadable ({e}); using defaults");
            let backup = path.with_extension(format!("json.broken-{}", unix_now()));
            let _ = std::fs::rename(path, &backup);
            (Settings::default(), LoadOutcome::Recovered(backup))
        }
    }
}

/// Write atomically (temp file + rename) with owner-only permissions.
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(serde_json::to_string_pretty(s).map_err(std::io::Error::other)?.as_bytes())?;
        f.sync_all()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("em-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn missing_file_gives_defaults() {
        let d = tmp_dir("missing");
        let (s, o) = load(&d.join(FILE_NAME));
        assert_eq!(o, LoadOutcome::Missing);
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn round_trip_keeps_values() {
        let d = tmp_dir("roundtrip");
        let p = d.join(FILE_NAME);
        let s = Settings {
            their_lang: "en".into(),
            mode: OutgoingMode::Text,
            pace: Pace::Sentence,
            voice_source: VoiceSource::Clone,
            overlay: OverlaySettings { lines: 4, ..Default::default() },
            ..Default::default()
        };
        save(&p, &s).unwrap();
        let (back, o) = load(&p);
        assert_eq!(o, LoadOutcome::Loaded);
        assert_eq!(back, s);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn older_partial_file_fills_defaults_and_new_hotkeys() {
        let d = tmp_dir("partial");
        let p = d.join(FILE_NAME);
        std::fs::write(&p, r#"{"version":0,"theirLang":"en","hotkeys":{"toggleMute":"Control+Alt+K"}}"#).unwrap();
        let (s, o) = load(&p);
        assert_eq!(o, LoadOutcome::Loaded);
        assert_eq!(s.their_lang, "en");
        assert_eq!(s.my_lang, "id");
        assert_eq!(s.version, SETTINGS_VERSION);
        assert_eq!(s.hotkeys["toggleMute"], "Control+Alt+K");
        assert_eq!(s.hotkeys["togglePrivate"], "Control+Alt+P");
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = Settings {
            overlay: OverlaySettings { opacity: 3.0, lines: 0, text_size: "huge".into(), ..Default::default() },
            ui_language: "fr".into(),
            ..Default::default()
        }
        .normalize();
        assert_eq!(s.overlay.opacity, 0.9);
        assert_eq!(s.overlay.lines, 1);
        assert_eq!(s.overlay.text_size, "m");
        assert_eq!(s.ui_language, "auto");
    }

    #[test]
    fn corrupt_file_is_moved_aside_not_deleted() {
        let d = tmp_dir("corrupt");
        let p = d.join(FILE_NAME);
        std::fs::write(&p, "{not json").unwrap();
        let (s, o) = load(&p);
        assert_eq!(s, Settings::default());
        let LoadOutcome::Recovered(backup) = o else { panic!("expected recovery") };
        assert_eq!(std::fs::read_to_string(backup).unwrap(), "{not json");
        assert!(!p.exists());
    }
}
