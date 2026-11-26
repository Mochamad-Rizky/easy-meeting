//! Tauri commands and the status snapshot sent to the UI.

use em_core::apple::protocol::Pace;
use em_core::error::{AppError, AppResult, ErrorCode, OrCode};
use em_core::router::{OutgoingMode, OutgoingRouter};
use em_core::settings::Settings;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::outgoing::{speech_locale, OutgoingSession, SessionConfig};
use crate::state::{AppState, RuntimeStatus, SessionState};
use crate::voice::{self, VoiceSource, VoiceSummary};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    pub mode: OutgoingMode,
    pub muted: bool,
    pub my_lang: String,
    pub their_lang: String,
    pub last_error: Option<AppError>,
    pub voice: VoiceSummary,
    pub pace: Pace,
}

pub fn build_status(rt: &RuntimeStatus, router: &OutgoingRouter, voice: &VoiceSummary, pace: Pace) -> AppStatus {
    AppStatus {
        blackhole_found: rt.blackhole_found,
        input_device: rt.input_device.clone(),
        speaker_warning: rt.speaker_warning,
        session: rt.session.clone(),
        mode: router.effective_mode(),
        muted: router.muted,
        my_lang: router.my_lang.clone(),
        their_lang: router.their_lang.clone(),
        last_error: rt.last_error.clone(),
        voice: voice.clone(),
        pace,
    }
}

pub fn current_status(state: &AppState) -> AppStatus {
    let rt = state.runtime.lock().clone();
    let router = state.router.lock().clone();
    let voice = state.voice.lock().summary();
    build_status(&rt, &router, &voice, *state.pace.lock())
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

const LANGS: [&str; 3] = ["id", "en", "ja"];

#[tauri::command]
pub async fn start_session(app: AppHandle, state: State<'_, AppState>, cfg: SessionConfig) -> AppResult<AppStatus> {
    if !LANGS.contains(&cfg.my_lang.as_str()) || !LANGS.contains(&cfg.their_lang.as_str()) {
        return Err(AppError::new(ErrorCode::UnsupportedLanguage, format!("{} → {}", cfg.my_lang, cfg.their_lang)));
    }
    let mut slot = state.session.lock().await;
    if let Some(old) = slot.take() {
        old.stop().await;
    }
    if let Err(e) = state.ensure_engine(&app) {
        let err = AppError::from_anyhow(&e, ErrorCode::AudioOpen);
        state.runtime.lock().last_error = Some(err.clone());
        publish(&app, &state);
        return Err(err);
    }
    {
        let mut r = state.router.lock();
        r.my_lang = cfg.my_lang.clone();
        r.their_lang = cfg.their_lang.clone();
        r.session_active = true;
    }
    state.update_settings(|s| {
        s.my_lang = cfg.my_lang.clone();
        s.their_lang = cfg.their_lang.clone();
    });
    {
        let mut rt = state.runtime.lock();
        rt.session = SessionState::Connecting;
        rt.last_error = None;
    }
    let started = {
        let engine = state.engine.lock();
        let engine = engine.as_ref().expect("engine started above");
        OutgoingSession::start(app.clone(), cfg, state.router.clone(), engine)
    };
    match started {
        Ok(sess) => {
            *slot = Some(sess);
            Ok(publish(&app, &state))
        }
        Err(e) => {
            let err = AppError::new(ErrorCode::SessionStart, e);
            {
                state.router.lock().session_active = false;
                let mut rt = state.runtime.lock();
                rt.session = SessionState::Failed { error: err.clone() };
                rt.last_error = Some(err.clone());
            }
            publish(&app, &state);
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn stop_session(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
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
    state.update_settings(|s| s.mode = mode);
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
        let s = state.settings.lock();
        r.my_lang = next_my_lang(&r.my_lang, &s.my_lang, &s.secondary_lang);
        was && !r.decide().translation_to_output
    };
    if cancel {
        state.cancel_translation();
    }
    // Dictation is per language: restart it with the new locale.
    let lang = state.router.lock().my_lang.clone();
    if let Some(h) = state.helper.lock().as_ref() {
        h.start_speech(speech_locale(&lang), *state.pace.lock());
    }
    publish(&app, &state)
}

/// Live (phrase by phrase) or whole sentences; applies immediately to a running session.
#[tauri::command]
pub fn set_pace(app: AppHandle, state: State<'_, AppState>, pace: Pace) -> AppStatus {
    *state.pace.lock() = pace;
    state.update_settings(|s| s.pace = pace);
    let lang = state.router.lock().my_lang.clone();
    if let Some(h) = state.helper.lock().as_ref() {
        h.start_speech(speech_locale(&lang), pace);
    }
    publish(&app, &state)
}

#[tauri::command]
pub fn start_voice_engine(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
    voice::start_engine(&app, &state.voice)?;
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn set_voice_source(app: AppHandle, state: State<'_, AppState>, source: VoiceSource) -> AppResult<AppStatus> {
    state.voice.lock().source = source;
    state.update_settings(|s| s.voice_source = source);
    if source == VoiceSource::Clone {
        voice::start_engine(&app, &state.voice)?;
    }
    // Switching voices mid-utterance: drop what is queued in the old voice.
    state.cancel_translation();
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn start_voice_recording(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
    state.ensure_engine(&app).map_err(|e| AppError::from_anyhow(&e, ErrorCode::AudioOpen))?;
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
pub async fn stop_voice_recording(app: AppHandle, state: State<'_, AppState>, script: String) -> AppResult<f32> {
    let (samples, mic_hz) = {
        let engine = state.engine.lock();
        let e = engine.as_ref().or_code(ErrorCode::MicNotActive)?;
        let samples = e.recorder.lock().take().unwrap_or_default();
        (samples, e.mic_hz)
    };
    state.voice.lock().recording = false;
    let dir = voice::voice_dir(&app).or_code(ErrorCode::VoiceSaveFailed)?;
    // Keep the specific code (too short / too long) when validation failed.
    let saved = voice::save_reference(&dir, &samples, mic_hz, &script)
        .map_err(|e| e.downcast::<AppError>().unwrap_or_else(|e| AppError::new(ErrorCode::VoiceSaveFailed, e)));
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
        c.set_voice(&wav, &script).await.or_code(ErrorCode::VoiceRejected)?;
        state.voice.lock().engine = voice::VoiceEngineState::Ready;
        publish(&app, &state);
    }
    Ok(seconds)
}

/// Speak `text` with the cloned voice on the Mac's speakers (not into the meeting).
#[tauri::command]
pub async fn test_voice(state: State<'_, AppState>, text: String, lang: String) -> AppResult<()> {
    let client = state.voice.lock().client.clone().or_code(ErrorCode::VoiceNotReady)?;
    let mut pcm: Vec<i16> = Vec::new();
    client
        .synthesize(&text, &lang, |c| {
            pcm.extend(c);
            true
        })
        .await
        .or_code(ErrorCode::VoiceTestFailed)?;
    let path = std::env::temp_dir().join("easy-meeting-voice-test.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 24_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).or_code(ErrorCode::VoiceTestFailed)?;
    for s in pcm {
        w.write_sample(s).or_code(ErrorCode::VoiceTestFailed)?;
    }
    w.finalize().or_code(ErrorCode::VoiceTestFailed)?;
    std::process::Command::new("afplay").arg(&path).spawn().or_code(ErrorCode::VoiceTestFailed)?;
    Ok(())
}

/// The quick toggle flips between the primary and the secondary language.
pub fn next_my_lang(current: &str, primary: &str, secondary: &str) -> String {
    if current == primary { secondary } else { primary }.to_string()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().clone()
}

/// Replace the user settings (from the Settings screen) and apply what is live.
#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Settings {
    let saved = state.update_settings(|s| *s = settings);
    state.router.lock().passthrough_when_idle = saved.passthrough_when_idle;
    let _ = app.emit("settings", &saved);
    publish(&app, &state);
    saved
}

pub fn transcript_file_name(unix_secs: u64) -> String {
    format!("transkrip-{unix_secs}.md")
}

/// Save the transcript markdown under ~/Documents/Easy Meeting and return the path.
#[tauri::command]
pub fn export_transcript(app: AppHandle, markdown: String) -> AppResult<String> {
    use tauri::Manager;
    let dir = app.path().document_dir().or_code(ErrorCode::ExportFailed)?.join("Easy Meeting");
    std::fs::create_dir_all(&dir).or_code(ErrorCode::ExportFailed)?;
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default();
    let path = dir.join(transcript_file_name(secs));
    std::fs::write(&path, markdown).or_code(ErrorCode::ExportFailed)?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::{OutgoingMode, OutgoingRouter};

    fn router() -> OutgoingRouter {
        OutgoingRouter {
            passthrough_when_idle: true,
            mode: OutgoingMode::Voice,
            muted: false,
            my_lang: "id".into(),
            their_lang: "ja".into(),
            blackhole_available: true,
            session_active: true,
        }
    }

    #[test]
    fn status_serializes_for_ui() {
        let st = build_status(&RuntimeStatus::default(), &router(), &VoiceSummary::default(), Pace::Live);
        let json = serde_json::to_string(&st).unwrap();
        assert!(json.contains("\"session\":{\"state\":\"idle\"}"));
        assert!(json.contains("\"mode\":\"voice\""));
        assert!(json.contains("\"source\":\"system\""));
        assert!(!json.contains("apiKey"));
        assert!(json.contains("\"pace\":\"live\""));
    }

    #[test]
    fn my_lang_toggle_uses_secondary() {
        assert_eq!(next_my_lang("id", "id", "en"), "en");
        assert_eq!(next_my_lang("en", "id", "en"), "id");
        assert_eq!(next_my_lang("ja", "id", "ja"), "id");
        assert_eq!(next_my_lang("ko", "id", "en"), "id", "unknown current falls back to primary");
    }

    #[test]
    fn transcript_file_name_uses_timestamp() {
        assert_eq!(transcript_file_name(1_764_115_200), "transkrip-1764115200.md");
    }
}
