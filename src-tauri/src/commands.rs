//! Tauri commands and the status snapshot sent to the UI.

use em_core::router::{OutgoingMode, OutgoingRouter};
use em_core::secrets::{mask, SecretStore};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::outgoing::{OutgoingSession, SessionConfig};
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

const LANGS: [&str; 3] = ["id", "en", "ja"];

#[tauri::command]
pub async fn start_session(
    app: AppHandle,
    state: State<'_, AppState>,
    cfg: SessionConfig,
) -> Result<AppStatus, String> {
    if !LANGS.contains(&cfg.my_lang.as_str()) || !LANGS.contains(&cfg.their_lang.as_str()) {
        return Err("Bahasa tidak didukung".into());
    }
    let key = state
        .secret
        .get()
        .map_err(|e| format!("Gagal membaca Keychain: {e}"))?
        .ok_or("API key Gemini belum diisi")?;
    let mut slot = state.session.lock().await;
    if let Some(old) = slot.take() {
        old.stop().await;
    }
    state.apply_probe(&crate::audio_io::probe());
    {
        let mut r = state.router.lock();
        r.my_lang = cfg.my_lang.clone();
        r.their_lang = cfg.their_lang.clone();
    }
    {
        let mut rt = state.runtime.lock();
        rt.session = SessionState::Connecting;
        rt.last_error = None;
    }
    publish(&app, &state);
    match OutgoingSession::start(app.clone(), cfg, state.router.clone(), key).await {
        Ok(sess) => {
            *state.mixer.lock() = Some(sess.mixer.clone());
            *slot = Some(sess);
            Ok(publish(&app, &state))
        }
        Err(e) => {
            {
                let mut rt = state.runtime.lock();
                rt.session = SessionState::Idle;
                rt.last_error = Some(format!("Gagal memulai: {e}"));
            }
            publish(&app, &state);
            Err(format!("Gagal memulai: {e}"))
        }
    }
}

#[tauri::command]
pub async fn stop_session(app: AppHandle, state: State<'_, AppState>) -> Result<AppStatus, String> {
    if let Some(sess) = state.session.lock().await.take() {
        sess.stop().await;
    }
    *state.mixer.lock() = None;
    state.runtime.lock().session = SessionState::Idle;
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn set_mode(app: AppHandle, state: State<'_, AppState>, mode: OutgoingMode) -> AppStatus {
    if state.router.lock().set_mode(mode) {
        state.cancel_translation();
    }
    publish(&app, &state)
}

#[tauri::command]
pub fn set_muted(app: AppHandle, state: State<'_, AppState>, muted: bool) -> AppStatus {
    if state.router.lock().set_muted(muted) {
        state.cancel_translation();
    }
    publish(&app, &state)
}

#[tauri::command]
pub fn cancel_playback(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    state.cancel_translation();
    publish(&app, &state)
}

#[tauri::command]
pub fn toggle_my_lang(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    let cancel = {
        let mut r = state.router.lock();
        let was = r.decide().translation_to_output;
        r.my_lang = if r.my_lang == "id" { "en".into() } else { "id".into() };
        was && !r.decide().translation_to_output
    };
    if cancel {
        state.cancel_translation();
    }
    publish(&app, &state)
}

pub fn transcript_file_name(unix_secs: u64) -> String {
    format!("transkrip-{unix_secs}.md")
}

/// Save the transcript markdown under ~/Documents/Easy Meeting and return the path.
#[tauri::command]
pub fn export_transcript(app: AppHandle, markdown: String) -> Result<String, String> {
    use tauri::Manager;
    let dir = app
        .path()
        .document_dir()
        .map_err(|e| e.to_string())?
        .join("Easy Meeting");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let path = dir.join(transcript_file_name(secs));
    std::fs::write(&path, markdown).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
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
    fn transcript_file_name_uses_timestamp() {
        assert_eq!(transcript_file_name(1_764_115_200), "transkrip-1764115200.md");
    }

    #[test]
    fn status_without_key() {
        let st = build_status(&MemorySecret::default(), &RuntimeStatus::default(), &router());
        assert!(!st.has_api_key);
        assert_eq!(st.api_key_masked, None);
    }
}
