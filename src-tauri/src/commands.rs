//! Tauri commands and the status snapshot sent to the UI.

use em_core::router::{OutgoingMode, OutgoingRouter};
use em_core::secrets::{mask, SecretStore};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::{AppState, RuntimeStatus, SessionState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub has_api_key: bool,
    pub api_key_masked: Option<String>,
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    pub mode: OutgoingMode,
    pub muted: bool,
    pub my_lang: String,
    pub their_lang: String,
    pub last_error: Option<String>,
}

pub fn build_status(secret: &dyn SecretStore, rt: &RuntimeStatus, router: &OutgoingRouter) -> AppStatus {
    let (key, key_error) = match secret.get() {
        Ok(k) => (k, None),
        Err(e) => (None, Some(format!("Gagal membaca Keychain: {e}"))),
    };
    AppStatus {
        has_api_key: key.is_some(),
        api_key_masked: key.as_deref().map(mask),
        blackhole_found: rt.blackhole_found,
        input_device: rt.input_device.clone(),
        speaker_warning: rt.speaker_warning,
        session: rt.session.clone(),
        mode: router.effective_mode(),
        muted: router.muted,
        my_lang: router.my_lang.clone(),
        their_lang: router.their_lang.clone(),
        last_error: rt.last_error.clone().or(key_error),
    }
}

pub fn current_status(state: &AppState) -> AppStatus {
    let rt = state.runtime.lock().clone();
    let router = state.router.lock().clone();
    build_status(&state.secret, &rt, &router)
}

/// Snapshot the status and broadcast it to every window.
pub fn publish(app: &AppHandle, state: &AppState) -> AppStatus {
    let st = current_status(state);
    let _ = app.emit("status", &st);
    st
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> AppStatus {
    current_status(&state)
}

#[tauri::command]
pub fn set_api_key(app: AppHandle, state: State<'_, AppState>, key: String) -> Result<AppStatus, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("API key tidak boleh kosong".into());
    }
    state.secret.set(key).map_err(|e| format!("Gagal menyimpan ke Keychain: {e}"))?;
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn clear_api_key(app: AppHandle, state: State<'_, AppState>) -> Result<AppStatus, String> {
    state.secret.delete().map_err(|e| format!("Gagal menghapus dari Keychain: {e}"))?;
    Ok(publish(&app, &state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::{OutgoingMode, OutgoingRouter};
    use em_core::secrets::{MemorySecret, SecretStore};

    fn router() -> OutgoingRouter {
        OutgoingRouter { mode: OutgoingMode::Voice, muted: false, my_lang: "id".into(), their_lang: "ja".into(), blackhole_available: true }
    }

    #[test]
    fn status_masks_key() {
        let s = MemorySecret::default();
        s.set("FAKEKEY1234567890xyz").unwrap();
        let st = build_status(&s, &RuntimeStatus::default(), &router());
        assert!(st.has_api_key);
        assert_eq!(st.api_key_masked.as_deref(), Some("FAKEKE…xyz"));
        let json = serde_json::to_string(&st).unwrap();
        assert!(!json.contains("FAKEKEY1234567890xyz"));
        assert!(json.contains("\"hasApiKey\":true"));
        assert!(json.contains("\"session\":{\"state\":\"idle\"}"));
        assert!(json.contains("\"mode\":\"voice\""));
    }

    #[test]
    fn status_without_key() {
        let st = build_status(&MemorySecret::default(), &RuntimeStatus::default(), &router());
        assert!(!st.has_api_key);
        assert_eq!(st.api_key_masked, None);
    }
}
