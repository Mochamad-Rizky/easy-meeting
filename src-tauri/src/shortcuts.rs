//! Global hotkeys (Control+Option+key) so the user can switch modes while Zoom is focused.

use em_core::router::OutgoingMode;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{Code, Shortcut, ShortcutState};

use crate::commands;
use crate::state::AppState;

/// Control+Option avoids Cmd+Shift+3/4/5, which macOS reserves for screenshots.
pub const SHORTCUTS: [&str; 6] =
    ["Control+Alt+1", "Control+Alt+2", "Control+Alt+3", "Control+Alt+M", "Control+Alt+X", "Control+Alt+L"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Mode(OutgoingMode),
    ToggleMute,
    Cancel,
    ToggleMyLang,
}

pub fn action_for(code: Code) -> Option<Action> {
    Some(match code {
        Code::Digit1 => Action::Mode(OutgoingMode::Off),
        Code::Digit2 => Action::Mode(OutgoingMode::Text),
        Code::Digit3 => Action::Mode(OutgoingMode::Voice),
        Code::KeyM => Action::ToggleMute,
        Code::KeyX => Action::Cancel,
        Code::KeyL => Action::ToggleMyLang,
        _ => return None,
    })
}

/// Shown briefly on the overlay: the user is looking at the meeting, not at us (FR-KEY-3).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Notice {
    pub kind: &'static str,
    pub value: String,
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
            Notice { kind: "mute", value: if muted { "on" } else { "off" }.into() }
        }
        Action::Cancel => {
            commands::cancel_playback(app.clone(), state);
            Notice { kind: "cancel", value: String::new() }
        }
        Action::ToggleMyLang => {
            let st = commands::toggle_my_lang(app.clone(), state);
            Notice { kind: "lang", value: st.my_lang }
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
            if let Some(action) = action_for(shortcut.key) {
                run_action(app, action);
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_plugin_global_shortcut::Code;

    #[test]
    fn maps_codes_to_actions() {
        assert_eq!(action_for(Code::Digit1), Some(Action::Mode(OutgoingMode::Off)));
        assert_eq!(action_for(Code::Digit2), Some(Action::Mode(OutgoingMode::Text)));
        assert_eq!(action_for(Code::Digit3), Some(Action::Mode(OutgoingMode::Voice)));
        assert_eq!(action_for(Code::KeyM), Some(Action::ToggleMute));
        assert_eq!(action_for(Code::KeyX), Some(Action::Cancel));
        assert_eq!(action_for(Code::KeyL), Some(Action::ToggleMyLang));
        assert_eq!(action_for(Code::KeyQ), None);
    }

    #[test]
    fn registers_six_shortcuts() {
        assert_eq!(SHORTCUTS.len(), 6);
        assert!(SHORTCUTS.iter().all(|s| s.starts_with("Control+Alt+")));
    }
}
