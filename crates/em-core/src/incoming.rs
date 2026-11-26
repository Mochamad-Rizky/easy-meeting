//! Participants' side (FR-IN): which meeting apps to tap, and subtitle settings.

use serde::{Deserialize, Serialize};

/// A meeting app the process tap recognizes. Bundle ids match by prefix, so helper
/// processes count too (Chrome plays Meet audio from "com.google.Chrome.helper").
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingApp {
    pub id: &'static str,
    pub name: &'static str,
    pub bundle_prefixes: &'static [&'static str],
}

pub const MEETING_APPS: &[MeetingApp] = &[
    MeetingApp { id: "zoom", name: "Zoom", bundle_prefixes: &["us.zoom.xos"] },
    MeetingApp {
        id: "teams",
        name: "Microsoft Teams",
        bundle_prefixes: &["com.microsoft.teams2", "com.microsoft.teams"],
    },
    MeetingApp { id: "chrome", name: "Google Chrome", bundle_prefixes: &["com.google.Chrome"] },
    // Safari and other WebKit apps play web audio from the shared WebKit GPU process.
    MeetingApp { id: "safari", name: "Safari", bundle_prefixes: &["com.apple.Safari", "com.apple.WebKit.GPU"] },
    MeetingApp {
        id: "arc",
        name: "Arc",
        bundle_prefixes: &["company.thebrowser.Browser", "company.thebrowser.browser"],
    },
    MeetingApp { id: "edge", name: "Microsoft Edge", bundle_prefixes: &["com.microsoft.edgemac"] },
    MeetingApp {
        id: "firefox",
        name: "Firefox",
        bundle_prefixes: &["org.mozilla.firefox", "org.mozilla.plugincontainer"],
    },
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SubtitleSettings {
    /// Off until the user turns it on: it needs the System Audio Recording permission.
    pub enabled: bool,
    /// "auto" (every known meeting app) or a `MeetingApp::id`.
    pub source: String,
    /// When the user saw the consent reminder about others' speech (FR-TRN-5).
    pub reminded_at: Option<String>,
}

impl Default for SubtitleSettings {
    fn default() -> Self {
        Self { enabled: false, source: "auto".into(), reminded_at: None }
    }
}

/// Bundle-id prefixes to tap for a source setting.
pub fn tap_targets(source: &str) -> Vec<String> {
    let apps: Vec<&MeetingApp> = match MEETING_APPS.iter().find(|a| a.id == source) {
        Some(a) => vec![a],
        None => MEETING_APPS.iter().collect(),
    };
    apps.iter().flat_map(|a| a.bundle_prefixes.iter().map(|p| p.to_string())).collect()
}

/// Friendly name for a tapped bundle id ("com.google.Chrome.helper" → "Google Chrome").
pub fn app_name(bundle_id: &str) -> String {
    MEETING_APPS
        .iter()
        .find(|a| a.bundle_prefixes.iter().any(|p| bundle_id.starts_with(p)))
        .map_or_else(|| bundle_id.to_string(), |a| a.name.to_string())
}

/// Subtitle pipeline state shown in the UI.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SubtitleState {
    #[default]
    Off,
    /// Preparing dictation for their language (may download a model).
    Starting,
    /// Downloading the dictation model for their language.
    Downloading {
        percent: u8,
    },
    /// No meeting app is playing yet; retrying.
    Waiting,
    Listening {
        apps: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_taps_every_known_app_and_a_source_only_itself() {
        let all = tap_targets("auto");
        assert!(all.contains(&"us.zoom.xos".to_string()) && all.contains(&"com.google.Chrome".to_string()));
        assert_eq!(tap_targets("zoom"), vec!["us.zoom.xos"]);
        assert_eq!(tap_targets("unknown"), all, "unknown source falls back to auto");
        assert!(!all.iter().any(|b| b.starts_with("dev.easymeeting")), "never tap ourselves");
    }

    #[test]
    fn helper_processes_get_the_app_name() {
        assert_eq!(app_name("com.google.Chrome.helper"), "Google Chrome");
        assert_eq!(app_name("us.zoom.xos"), "Zoom");
        assert_eq!(app_name("pid:42"), "pid:42");
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = MEETING_APPS.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), MEETING_APPS.len());
    }
}
