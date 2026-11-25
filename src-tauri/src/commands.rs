//! Tauri commands and the status snapshot sent to the UI.

use em_core::router::{OutgoingMode, OutgoingRouter};
use em_core::secrets::{mask, SecretStore};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::outgoing::{OutgoingSession, SessionConfig};
use crate::state::{AppState, RuntimeStatus, SessionState};
use crate::voice::{self, VoiceSource, VoiceSummary};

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
    pub voice: VoiceSummary,
}

pub fn build_status(
    secret: &dyn SecretStore,
    rt: &RuntimeStatus,
    router: &OutgoingRouter,
    voice: &VoiceSummary,
) -> AppStatus {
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
        voice: voice.clone(),
    }
}

pub fn current_status(state: &AppState) -> AppStatus {
    let rt = state.runtime.lock().clone();
    let router = state.router.lock().clone();
    let voice = state.voice.lock().summary();
    build_status(&state.secret, &rt, &router, &voice)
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
    if let Err(e) = state.ensure_engine(&app) {
        let msg = format!("Gagal membuka audio: {e}");
        state.runtime.lock().last_error = Some(msg.clone());
        publish(&app, &state);
        return Err(msg);
    }
    {
        let mut r = state.router.lock();
        r.my_lang = cfg.my_lang.clone();
        r.their_lang = cfg.their_lang.clone();
        r.session_active = true;
    }
    {
        let mut rt = state.runtime.lock();
        rt.session = SessionState::Connecting;
        rt.last_error = None;
    }
    let sess = {
        let engine = state.engine.lock();
        let engine = engine.as_ref().expect("engine started above");
        OutgoingSession::start(app.clone(), cfg, state.router.clone(), key, engine, state.gate.clone())
    };
    *slot = Some(sess);
    Ok(publish(&app, &state))
}

#[tauri::command]
pub async fn stop_session(app: AppHandle, state: State<'_, AppState>) -> Result<AppStatus, String> {
    if let Some(sess) = state.session.lock().await.take() {
        sess.stop().await;
    }
    state.router.lock().session_active = false;
    state.cancel_translation();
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

#[tauri::command]
pub fn start_voice_engine(app: AppHandle, state: State<'_, AppState>) -> Result<AppStatus, String> {
    voice::start_engine(&app, &state.voice)?;
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn set_voice_source(app: AppHandle, state: State<'_, AppState>, source: VoiceSource) -> Result<AppStatus, String> {
    state.voice.lock().source = source;
    if source == VoiceSource::Clone {
        voice::start_engine(&app, &state.voice)?;
    }
    // Switching voices mid-utterance: drop what is queued in the old voice.
    state.cancel_translation();
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn start_voice_recording(app: AppHandle, state: State<'_, AppState>) -> Result<AppStatus, String> {
    state.ensure_engine(&app).map_err(|e| format!("Gagal membuka mikrofon: {e}"))?;
    if let Some(e) = state.engine.lock().as_ref() {
        *e.recorder.lock() = Some(Vec::new());
    }
    state.voice.lock().recording = true;
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn cancel_voice_recording(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    if let Some(e) = state.engine.lock().as_ref() {
        *e.recorder.lock() = None;
    }
    state.voice.lock().recording = false;
    publish(&app, &state)
}

/// Save the recording as the reference voice; returns its length in seconds.
#[tauri::command]
pub async fn stop_voice_recording(app: AppHandle, state: State<'_, AppState>, script: String) -> Result<f32, String> {
    let (samples, mic_hz) = {
        let engine = state.engine.lock();
        let e = engine.as_ref().ok_or("Mikrofon belum aktif")?;
        let samples = e.recorder.lock().take().unwrap_or_default();
        (samples, e.mic_hz)
    };
    state.voice.lock().recording = false;
    let dir = voice::voice_dir(&app).map_err(|e| e.to_string())?;
    let saved = voice::save_reference(&dir, &samples, mic_hz, &script).map_err(|e| e.to_string());
    let seconds = match saved {
        Ok(s) => s,
        Err(e) => {
            publish(&app, &state);
            return Err(e);
        }
    };
    let client = {
        let mut v = state.voice.lock();
        v.enrolled = true;
        v.client.clone()
    };
    publish(&app, &state);
    if let Some(c) = client {
        let (wav, _) = voice::reference_paths(&dir);
        c.set_voice(&wav, &script).await.map_err(|e| format!("Mesin suara menolak rekaman: {e}"))?;
        state.voice.lock().engine = voice::VoiceEngineState::Ready;
        publish(&app, &state);
    }
    Ok(seconds)
}

/// Speak `text` with the cloned voice on the Mac's speakers (not into the meeting).
#[tauri::command]
pub async fn test_voice(state: State<'_, AppState>, text: String, lang: String) -> Result<(), String> {
    let client = state.voice.lock().client.clone().ok_or("Mesin suara belum siap")?;
    let mut pcm: Vec<i16> = Vec::new();
    client
        .synthesize(&text, &lang, |c| {
            pcm.extend(c);
            true
        })
        .await
        .map_err(|e| e.to_string())?;
    let path = std::env::temp_dir().join("easy-meeting-voice-test.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 24_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
    for s in pcm {
        w.write_sample(s).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())?;
    std::process::Command::new("afplay").arg(&path).spawn().map_err(|e| e.to_string())?;
    Ok(())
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
        OutgoingRouter { mode: OutgoingMode::Voice, muted: false, my_lang: "id".into(), their_lang: "ja".into(), blackhole_available: true, session_active: true }
    }

    #[test]
    fn status_masks_key() {
        let s = MemorySecret::default();
        s.set("FAKEKEY1234567890xyz").unwrap();
        let st = build_status(&s, &RuntimeStatus::default(), &router(), &VoiceSummary::default());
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
        let st = build_status(&MemorySecret::default(), &RuntimeStatus::default(), &router(), &VoiceSummary::default());
        assert!(!st.has_api_key);
        assert_eq!(st.api_key_masked, None);
    }
}
