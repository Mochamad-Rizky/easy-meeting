//! Global hotkeys (FR-KEY). Bindings come from settings and can be changed or disabled;
//! Control+Option defaults avoid Cmd+Shift+3/4/5, which macOS reserves for screenshots.

use std::collections::BTreeMap;
use std::str::FromStr;

use em_core::router::OutgoingMode;
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::commands;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Mode(OutgoingMode),
    ToggleMute,
    Cancel,
    ToggleMyLang,
    ToggleOverlay,
    ToggleClickThrough,
    ToggleSession,
    TogglePrivate,
    ToggleTalk,
}

/// Settings key → action. Unknown keys are ignored.
pub fn action_for(id: &str) -> Option<Action> {
    Some(match id {
        "modeOriginal" => Action::Mode(OutgoingMode::Off),
        "modeText" => Action::Mode(OutgoingMode::Text),
        "modeVoice" => Action::Mode(OutgoingMode::Voice),
        "toggleMute" => Action::ToggleMute,
        "cancelSpeech" => Action::Cancel,
        "toggleMyLang" => Action::ToggleMyLang,
        "toggleOverlay" => Action::ToggleOverlay,
        "toggleClickThrough" => Action::ToggleClickThrough,
        "toggleSession" => Action::ToggleSession,
        "togglePrivate" => Action::TogglePrivate,
        "toggleTalk" => Action::ToggleTalk,
        _ => return None,
    })
}

/// Why a binding is not active, for the Hotkeys settings table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BindError {
    /// Not a valid accelerator ("Control+Alt+M").
    Invalid,
    /// Needs at least one of Control, Option or Command, or it would swallow normal typing.
    NoModifier,
    /// Another action uses the same keys.
    Duplicate,
    /// macOS or another app already owns it.
    Unavailable,
}

/// Parse and validate bindings; empty strings mean "disabled". Pure, so it is testable.
pub fn plan(bindings: &BTreeMap<String, String>) -> (Vec<(Shortcut, Action)>, BTreeMap<String, BindError>) {
    let mut ok: Vec<(Shortcut, Action, String)> = Vec::new();
    let mut errors = BTreeMap::new();
    for (id, acc) in bindings {
        let Some(action) = action_for(id) else { continue };
        if acc.trim().is_empty() {
            continue;
        }
        let Ok(sc) = Shortcut::from_str(acc) else {
            errors.insert(id.clone(), BindError::Invalid);
            continue;
        };
        use tauri_plugin_global_shortcut::Modifiers as M;
        if !sc.mods.intersects(M::CONTROL | M::ALT | M::SUPER) {
            errors.insert(id.clone(), BindError::NoModifier);
            continue;
        }
        if let Some((_, _, other)) = ok.iter().find(|(s, _, _)| s.id() == sc.id()) {
            errors.insert(id.clone(), BindError::Duplicate);
            errors.insert(other.clone(), BindError::Duplicate);
            continue;
        }
        ok.push((sc, action, id.clone()));
    }
    let ok = ok.into_iter().filter(|(_, _, id)| !errors.contains_key(id)).map(|(s, a, _)| (s, a)).collect();
    (ok, errors)
}

/// Shortcuts registered right now, so the handler can map a press to its action.
#[derive(Default)]
pub struct Registered(pub Mutex<Vec<(Shortcut, Action)>>);

/// (Re)register every binding from settings; returns the bindings that could not be used.
pub fn apply(app: &AppHandle) -> BTreeMap<String, BindError> {
    let bindings = app.state::<AppState>().settings.lock().hotkeys.clone();
    let (ok, mut errors) = plan(&bindings);
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut active = Vec::new();
    for (sc, action) in ok {
        match gs.register(sc) {
            Ok(()) => active.push((sc, action)),
            Err(e) => {
                tracing::warn!("hotkey {sc} unavailable: {e}");
                if let Some((id, _)) =
                    bindings.iter().find(|(_, acc)| Shortcut::from_str(acc).is_ok_and(|s| s.id() == sc.id()))
                {
                    errors.insert(id.clone(), BindError::Unavailable);
                }
            }
        }
    }
    *app.state::<Registered>().0.lock() = active;
    errors
}

/// Shown briefly on the overlay: the user is looking at the meeting, not at us (FR-KEY-3).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Notice {
    pub kind: &'static str,
    pub value: String,
}

fn on_off(b: bool) -> String {
    if b { "on" } else { "off" }.into()
}

fn run_action(app: &AppHandle, action: Action) {
    let state = app.state::<AppState>();
    let notice = match action {
        Action::Mode(m) => {
            let st = commands::set_mode(app.clone(), state, m);
            Notice {
                kind: "mode",
                value: serde_json::to_value(st.mode)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default(),
            }
        }
        Action::ToggleMute => {
            let muted = !state.router.lock().muted;
            commands::set_muted(app.clone(), state, muted);
            Notice { kind: "mute", value: on_off(muted) }
        }
        Action::Cancel => {
            commands::cancel_playback(app.clone(), state);
            Notice { kind: "cancel", value: String::new() }
        }
        Action::ToggleMyLang => {
            let st = commands::toggle_my_lang(app.clone(), state);
            Notice { kind: "lang", value: st.my_lang }
        }
        Action::ToggleOverlay => {
            let visible = app.get_webview_window("overlay").and_then(|w| w.is_visible().ok()).unwrap_or(false);
            let _ = commands::set_overlay_visible(app.clone(), !visible);
            return;
        }
        Action::ToggleClickThrough => {
            let saved = state.update_settings(|s| s.overlay.click_through = !s.overlay.click_through);
            commands::apply_overlay_settings(app, &saved);
            let _ = app.emit("settings", &saved);
            Notice { kind: "clickThrough", value: on_off(saved.overlay.click_through) }
        }
        Action::TogglePrivate => {
            let on = !state.settings.lock().providers.private_mode;
            commands::set_private_mode(app.clone(), state, on);
            Notice { kind: "private", value: on_off(on) }
        }
        Action::ToggleTalk => {
            let talking = !state.router.lock().talking;
            if state.router.lock().talk_mode != em_core::router::TalkMode::PushToTalk {
                commands::set_talk_mode(app.clone(), state.clone(), em_core::router::TalkMode::PushToTalk);
            }
            commands::apply_talking(app.clone(), app.state::<AppState>(), talking);
            Notice { kind: "talk", value: on_off(talking) }
        }
        Action::ToggleSession => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                let running = state.session.lock().await.is_some();
                let value = if running {
                    let _ = commands::stop_session(app.clone(), state).await;
                    "off"
                } else {
                    let s = state.settings.lock().clone();
                    let cfg = crate::outgoing::SessionConfig { my_lang: s.my_lang, their_lang: s.their_lang };
                    match commands::start_session(app.clone(), state, cfg).await {
                        Ok(_) => "on",
                        Err(_) => "failed",
                    }
                };
                let _ = app.emit("notice", &Notice { kind: "session", value: value.into() });
            });
            return;
        }
    };
    let _ = app.emit("notice", &notice);
}

pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app: &AppHandle, shortcut: &Shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action =
                app.state::<Registered>().0.lock().iter().find(|(s, _)| s.id() == shortcut.id()).map(|(_, a)| *a);
            if let Some(action) = action {
                run_action(app, action);
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn defaults_are_valid_and_distinct() {
        let (ok, errors) = plan(&em_core::settings::default_hotkeys());
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(ok.len(), 11);
    }

    #[test]
    fn every_default_key_has_an_action() {
        for id in em_core::settings::default_hotkeys().keys() {
            assert!(action_for(id).is_some(), "{id}");
        }
    }

    #[test]
    fn rejects_invalid_duplicate_and_bare_keys() {
        let (ok, errors) = plan(&map(&[
            ("toggleMute", "Control+Alt+M"),
            ("cancelSpeech", "Control+Alt+M"),
            ("modeText", "NotAKey+++"),
            ("modeVoice", "Shift+V"),
            ("toggleMyLang", ""),
            ("unknown", "Control+Alt+U"),
            ("toggleOverlay", "Command+Shift+H"),
        ]));
        assert_eq!(errors.get("toggleMute"), Some(&BindError::Duplicate));
        assert_eq!(errors.get("cancelSpeech"), Some(&BindError::Duplicate));
        assert_eq!(errors.get("modeText"), Some(&BindError::Invalid));
        assert_eq!(errors.get("modeVoice"), Some(&BindError::NoModifier));
        assert!(!errors.contains_key("toggleMyLang"), "empty means disabled, not an error");
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].1, Action::ToggleOverlay);
    }
}
