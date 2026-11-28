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
    /// Increases with every snapshot; the UI ignores snapshots older than one it already has
    /// (a command reply can arrive after a newer "status" event).
    pub seq: u64,
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
    pub session: SessionState,
    /// What actually happens now (idle, no virtual mic or same language override the choice).
    pub mode: OutgoingMode,
    /// What the user selected.
    pub chosen_mode: OutgoingMode,
    pub muted: bool,
    pub talk_mode: em_core::router::TalkMode,
    /// Push-to-talk is pressed.
    pub talking: bool,
    pub my_lang: String,
    pub their_lang: String,
    pub last_error: Option<AppError>,
    pub voice: VoiceSummary,
    pub pace: Pace,
    pub session_started_ms: Option<u64>,
    /// A cloud provider failed and a local one is used instead.
    pub provider_notice: Option<AppError>,
    /// Some stage would send data to a cloud provider right now (FR-PRV-7).
    pub cloud_active: bool,
    pub private_mode: bool,
    /// Speech-to-speech provider driving the session, if any.
    pub live_provider: Option<String>,
    pub usage: em_core::provider::Usage,
    pub subtitles: em_core::incoming::SubtitleState,
    pub dictation_download: Option<u8>,
    pub latency: em_core::metrics::LatencySummary,
}

pub fn build_status(
    rt: &RuntimeStatus,
    router: &OutgoingRouter,
    voice: &VoiceSummary,
    pace: Pace,
    ps: &em_core::provider::ProviderSettings,
    usage: em_core::provider::Usage,
    latency: em_core::metrics::LatencySummary,
) -> AppStatus {
    AppStatus {
        seq: 0,
        blackhole_found: rt.blackhole_found,
        input_device: rt.input_device.clone(),
        speaker_warning: rt.speaker_warning,
        session: rt.session.clone(),
        mode: router.effective_mode(),
        chosen_mode: router.mode,
        muted: router.muted,
        talk_mode: router.talk_mode,
        talking: router.talking,
        my_lang: router.my_lang.clone(),
        their_lang: router.their_lang.clone(),
        last_error: rt.last_error.clone(),
        voice: voice.clone(),
        pace,
        session_started_ms: rt.session_started_ms,
        provider_notice: rt.provider_notice.clone(),
        cloud_active: ps.uses_cloud(),
        private_mode: ps.private_mode,
        live_provider: rt.live_provider.clone(),
        usage,
        subtitles: rt.subtitles.clone(),
        dictation_download: rt.dictation_download,
        latency,
    }
}

pub fn current_status(state: &AppState) -> AppStatus {
    let rt = state.runtime.lock().clone();
    let router = state.router.lock().clone();
    let voice = state.voice.lock().summary();
    let ps = state.settings.lock().providers.clone();
    let usage = state.providers.usage.lock().clone();
    let latency = state.latency.lock().summary(em_core::metrics::Span::FinalToAudio);
    let mut st = build_status(&rt, &router, &voice, *state.pace.lock(), &ps, usage, latency);
    st.seq = state.status_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    st
}

/// Snapshot the status and broadcast it to every window.
pub fn publish(app: &AppHandle, state: &AppState) -> AppStatus {
    let st = current_status(state);
    let _ = app.emit("status", &st);
    crate::tray::refresh(app, &st, false);
    st
}

/// Quit after the user confirmed it in the UI (a session was running).
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    use tauri::Manager;
    if let Some(ts) = app.try_state::<crate::tray::TrayState>() {
        ts.allow_exit.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    app.exit(0);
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
            tracing::info!("session started");
            *slot = Some(sess);
            // Go live here, before replying: if the events task set it instead, its "status"
            // event could reach the UI before this reply, and the reply (still "connecting")
            // would then overwrite it and leave the UI stuck on "Starting…".
            {
                let mut rt = state.runtime.lock();
                rt.session = SessionState::Live;
                rt.session_started_ms = Some(em_core::transcript::now_ms());
            }
            state.latency.lock().clear();
            *state.providers.usage.lock() = Default::default();
            if state.settings.lock().overlay.show_on_session_start {
                let _ = set_overlay_visible(app.clone(), true);
            }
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
    let report = state.latency.lock().report();
    if !report.is_empty() {
        tracing::info!("session latency: {report}");
    }
    if let Some(sess) = state.session.lock().await.take() {
        sess.stop().await;
    }
    {
        let mut r = state.router.lock();
        r.session_active = false;
        r.talking = false;
    }
    state.cancel_translation();
    {
        let mut rt = state.runtime.lock();
        rt.session = SessionState::Idle;
        rt.session_started_ms = None;
    }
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
    let (lang, their) = {
        let r = state.router.lock();
        (r.my_lang.clone(), r.their_lang.clone())
    };
    if let Some(h) = state.helper.lock().as_ref() {
        h.start_speech(speech_locale(&lang), *state.pace.lock());
        crate::outgoing::prewarm_translation(h, &lang, &their);
    }
    publish(&app, &state)
}

/// Always listening, or push-to-talk for noisy rooms.
#[tauri::command]
pub fn set_talk_mode(app: AppHandle, state: State<'_, AppState>, mode: em_core::router::TalkMode) -> AppStatus {
    {
        let mut r = state.router.lock();
        r.talk_mode = mode;
        r.talking = false;
    }
    state.update_settings(|s| s.talk_mode = mode);
    publish(&app, &state)
}

/// Push-to-talk pressed or released. Releasing translates what was said right away.
#[tauri::command]
pub fn set_talking(app: AppHandle, window: tauri::Window, state: State<'_, AppState>, talking: bool) -> AppStatus {
    tracing::info!("push-to-talk: {} (from {} window)", if talking { "talking" } else { "done" }, window.label());
    apply_talking(app, state, talking)
}

pub fn apply_talking(app: AppHandle, state: State<'_, AppState>, talking: bool) -> AppStatus {
    let was = std::mem::replace(&mut state.router.lock().talking, talking);
    if was && !talking {
        if let Some(h) = state.helper.lock().as_ref() {
            h.flush_speech();
        }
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
    // Only auto-start when a voice was recorded before: the model is then already
    // downloaded. A first start (≈4 GB) needs explicit consent (FR-VOI-3).
    if source == VoiceSource::Clone && voice::has_reference(&app) {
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

/// Delete the reference recording (FR-VOI-8). Translations fall back to the system voice.
#[tauri::command]
pub fn delete_voice(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
    let dir = voice::voice_dir(&app).or_code(ErrorCode::Internal)?;
    let (wav, txt) = voice::reference_paths(&dir);
    for f in [wav, txt] {
        if f.exists() {
            std::fs::remove_file(&f).or_code(ErrorCode::Internal)?;
        }
    }
    {
        let mut v = state.voice.lock();
        v.enrolled = false;
        if v.engine == voice::VoiceEngineState::Ready {
            // The sidecar still holds the old voice in memory; restart it clean.
            v.kill();
        }
    }
    state.cancel_translation();
    Ok(publish(&app, &state))
}

/// Stop the voice engine to free its memory (FR-VOI-9).
#[tauri::command]
pub fn stop_voice_engine(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    state.voice.lock().kill();
    state.cancel_translation();
    publish(&app, &state)
}

/// A catalog entry with what is on this Mac.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModelView {
    #[serde(flatten)]
    pub model: em_core::voice::models::VoiceModel,
    pub installed: bool,
    /// Bytes on disk, including a partial download.
    pub disk_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModelsView {
    pub models: Vec<VoiceModelView>,
    /// Disk used by the engine's Python packages.
    pub packages_bytes: u64,
}

#[tauri::command]
pub async fn list_voice_models() -> VoiceModelsView {
    use em_core::voice::models;
    let cache = models::hub_cache();
    VoiceModelsView {
        models: models::CATALOG
            .iter()
            .map(|m| VoiceModelView {
                model: *m,
                installed: models::is_installed(&cache, m.id),
                disk_bytes: models::disk_bytes(&models::repo_dir(&cache, m.id)),
            })
            .collect(),
        packages_bytes: voice::packages_bytes(),
    }
}

#[tauri::command]
pub fn install_voice_model(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<AppStatus> {
    voice::install_model(&app, &state.voice, &id)?;
    Ok(publish(&app, &state))
}

/// Stop the running download, or dismiss a failed one.
#[tauri::command]
pub fn cancel_voice_model_install(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    state.voice.lock().cancel_download();
    publish(&app, &state)
}

#[tauri::command]
pub async fn uninstall_voice_model(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<AppStatus> {
    voice::uninstall_model(&state.voice, &id)?;
    state.cancel_translation();
    Ok(publish(&app, &state))
}

#[tauri::command]
pub fn set_voice_model(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<AppStatus> {
    voice::select_model(&app, &state.voice, &id)?;
    let model = state.voice.lock().model.clone();
    state.update_settings(|s| s.voice_model = model);
    state.cancel_translation();
    Ok(publish(&app, &state))
}

#[tauri::command]
pub async fn remove_voice_packages(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
    voice::remove_packages(&state.voice)?;
    state.cancel_translation();
    Ok(publish(&app, &state))
}

/// Play the saved reference recording on the Mac's speakers.
#[tauri::command]
pub fn play_reference(app: AppHandle) -> AppResult<()> {
    let dir = voice::voice_dir(&app).or_code(ErrorCode::Internal)?;
    let (wav, _) = voice::reference_paths(&dir);
    if !wav.is_file() {
        return Err(AppError::code(ErrorCode::VoiceNotReady));
    }
    std::process::Command::new("afplay").arg(&wav).spawn().or_code(ErrorCode::Internal)?;
    Ok(())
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

#[tauri::command]
pub fn list_providers(state: State<'_, AppState>) -> Vec<crate::providers::ProviderView> {
    let ps = state.settings.lock().providers.clone();
    crate::providers::list(&state.providers, &ps)
}

/// Save an API key (Keychain in release builds). The key never comes back to the UI.
#[tauri::command]
pub fn set_provider_key(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    key: String,
) -> AppResult<Vec<crate::providers::ProviderView>> {
    state.providers.set_key(&id, &key)?;
    state.runtime.lock().provider_notice = None;
    publish(&app, &state);
    Ok(list_providers(state))
}

#[tauri::command]
pub fn delete_provider_key(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<crate::providers::ProviderView>> {
    state.providers.delete_key(&id)?;
    publish(&app, &state);
    Ok(list_providers(state))
}

/// Make the smallest real request to check the key and settings.
#[tauri::command]
pub async fn test_provider(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let ps = state.settings.lock().providers.clone();
    crate::providers::test(&state.providers, &ps, &id).await
}

/// Open a provider's key or privacy page. Only URLs from the built-in catalog.
#[tauri::command]
pub fn open_provider_link(id: String, link: String) -> AppResult<()> {
    let p = em_core::provider::info(&id).or_code(ErrorCode::Internal)?;
    let url = if link == "privacy" { p.privacy_url } else { p.key_url };
    if !url.starts_with("https://") {
        return Err(AppError::new(ErrorCode::Internal, "no link"));
    }
    std::process::Command::new("open").arg(url).spawn().or_code(ErrorCode::Internal)?;
    Ok(())
}

/// Turn participants' subtitles on or off, or change the meeting app, even mid-session.
#[tauri::command]
pub fn set_subtitles(app: AppHandle, state: State<'_, AppState>, enabled: bool, source: String) -> AppStatus {
    let saved = state.update_settings(|s| {
        s.subtitles.enabled = enabled;
        s.subtitles.source = source;
        if enabled && s.subtitles.reminded_at.is_none() {
            s.subtitles.reminded_at = Some(now_rfc3339());
        }
    });
    let helper = state.helper.lock().clone();
    if let Some(h) = helper {
        h.stop_tap();
        if enabled {
            let (lang, mine) = {
                let r = state.router.lock();
                (r.their_lang.clone(), r.my_lang.clone())
            };
            crate::outgoing::prewarm_translation(&h, &lang, &mine);
            crate::outgoing::start_subtitles(&h, &lang, *state.pace.lock());
            state.runtime.lock().subtitles = em_core::incoming::SubtitleState::Starting;
        } else {
            h.stop_them_speech();
            state.runtime.lock().subtitles = em_core::incoming::SubtitleState::Off;
        }
    }
    let _ = app.emit("settings", &saved);
    publish(&app, &state)
}

fn now_rfc3339() -> String {
    let ms = em_core::transcript::now_ms();
    format!("unix-ms:{ms}")
}

/// Save hotkey bindings (action id → accelerator, "" disables) and register them.
/// Returns the bindings that could not be activated and why (FR-KEY-2).
#[tauri::command]
pub fn set_hotkeys(
    app: AppHandle,
    state: State<'_, AppState>,
    hotkeys: std::collections::BTreeMap<String, String>,
) -> std::collections::BTreeMap<String, crate::shortcuts::BindError> {
    let saved = state.update_settings(|s| s.hotkeys = hotkeys);
    let _ = app.emit("settings", &saved);
    crate::shortcuts::apply(&app)
}

/// Re-check audio devices (BlackHole installed, mic present) after the user changed something.
#[tauri::command]
pub fn refresh_devices(app: AppHandle, state: State<'_, AppState>) -> AppStatus {
    state.apply_probe(&crate::audio_io::probe());
    publish(&app, &state)
}

/// Open the microphone, which makes macOS ask for permission the first time (FR-ONB-6).
#[tauri::command]
pub fn request_mic(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppStatus> {
    state.ensure_engine(&app).map_err(|e| AppError::from_anyhow(&e, ErrorCode::AudioOpen))?;
    Ok(publish(&app, &state))
}

/// Meeting apps the subtitle source picker offers.
#[tauri::command]
pub fn meeting_apps() -> Vec<em_core::incoming::MeetingApp> {
    em_core::incoming::MEETING_APPS.to_vec()
}

/// Force every stage to local providers right now (FR-PRV-14).
#[tauri::command]
pub fn set_private_mode(app: AppHandle, state: State<'_, AppState>, on: bool) -> AppStatus {
    let saved = state.update_settings(|s| s.providers.private_mode = on);
    if on {
        if let Some(q) = state.tts_queue.lock().take() {
            q.cancel();
        }
        // Stop streaming the mic to a speech-to-speech provider immediately.
        let helper = state.helper.lock().clone();
        if let (Some(engine), Some(h)) = (state.engine.lock().as_ref(), helper) {
            *engine.sink.lock() = Some(crate::engine::Sink::Helper(h));
        }
        let mut rt = state.runtime.lock();
        rt.provider_notice = None;
        rt.live_provider = None;
    }
    let _ = app.emit("settings", &saved);
    publish(&app, &state)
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
    if let Some(e) = state.engine.lock().as_ref() {
        e.mixer.set_monitor_gain(saved.monitor_volume);
    }
    // Provider or voice may have changed: the next sentence builds a fresh cloud voice queue.
    if let Some(q) = state.tts_queue.lock().take() {
        q.cancel();
    }
    apply_overlay_settings(&app, &saved);
    let _ = app.emit("settings", &saved);
    publish(&app, &state);
    saved
}

/// Only letters, digits, '-' and '_' survive; empty → "easy-meeting".
pub fn safe_file_stem(stem: &str) -> String {
    let s: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(80).collect();
    if s.is_empty() {
        "easy-meeting".into()
    } else {
        s
    }
}

fn transcripts_dir(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    use tauri::Manager;
    Ok(app.path().document_dir().or_code(ErrorCode::ExportFailed)?.join("Easy Meeting"))
}

/// Save an exported transcript under ~/Documents/Easy Meeting and return its path.
/// The UI renders the content (Markdown, plain text or SRT) and picks the file stem.
#[tauri::command]
pub fn export_transcript(app: AppHandle, content: String, stem: String, extension: String) -> AppResult<String> {
    if !["md", "txt", "srt"].contains(&extension.as_str()) {
        return Err(AppError::new(ErrorCode::ExportFailed, format!("unsupported extension {extension}")));
    }
    let dir = transcripts_dir(&app)?;
    std::fs::create_dir_all(&dir).or_code(ErrorCode::ExportFailed)?;
    let mut path = dir.join(format!("{}.{extension}", safe_file_stem(&stem)));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{}-{n}.{extension}", safe_file_stem(&stem)));
        n += 1;
    }
    std::fs::write(&path, content).or_code(ErrorCode::ExportFailed)?;
    Ok(path.display().to_string())
}

/// Folders the UI may open in Finder.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Folder {
    Data,
    Logs,
    Voice,
    Transcripts,
}

fn folder_path(app: &AppHandle, f: Folder) -> AppResult<std::path::PathBuf> {
    use tauri::Manager;
    let p = app.path();
    Ok(match f {
        Folder::Data => p.app_data_dir().or_code(ErrorCode::Internal)?,
        Folder::Logs => p.app_log_dir().or_code(ErrorCode::Internal)?,
        Folder::Voice => voice::voice_dir(&app.clone()).or_code(ErrorCode::Internal)?,
        Folder::Transcripts => transcripts_dir(app)?,
    })
}

#[tauri::command]
pub fn open_folder(app: AppHandle, folder: Folder) -> AppResult<()> {
    let dir = folder_path(&app, folder)?;
    std::fs::create_dir_all(&dir).or_code(ErrorCode::Internal)?;
    std::process::Command::new("open").arg(&dir).spawn().or_code(ErrorCode::Internal)?;
    Ok(())
}

/// Select an exported file in Finder. Only files inside our transcript folder.
#[tauri::command]
pub fn reveal_export(app: AppHandle, path: String) -> AppResult<()> {
    let base = transcripts_dir(&app)?;
    let p = std::path::PathBuf::from(&path);
    if !p.starts_with(&base) || path.contains("..") {
        return Err(AppError::new(ErrorCode::Internal, "path outside the transcript folder"));
    }
    std::process::Command::new("open").arg("-R").arg(&p).spawn().or_code(ErrorCode::Internal)?;
    Ok(())
}

/// System Settings panes the UI links to (FR-ONB-3).
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPane {
    Microphone,
    AudioCapture,
    Sound,
    LanguageRegion,
    SpokenContent,
}

pub fn settings_pane_url(p: SettingsPane) -> &'static str {
    match p {
        SettingsPane::Microphone => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        SettingsPane::AudioCapture => "x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture",
        SettingsPane::Sound => "x-apple.systempreferences:com.apple.Sound-Settings.extension",
        SettingsPane::LanguageRegion => "x-apple.systempreferences:com.apple.Localization-Settings.extension",
        SettingsPane::SpokenContent => "x-apple.systempreferences:com.apple.Accessibility-Settings.extension",
    }
}

#[tauri::command]
pub fn open_system_settings(pane: SettingsPane) -> AppResult<()> {
    std::process::Command::new("open").arg(settings_pane_url(pane)).spawn().or_code(ErrorCode::Internal)?;
    Ok(())
}

fn command_output(cmd: &str, args: &[&str]) -> String {
    std::process::Command::new(cmd)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Text for bug reports (FR-SET-5): versions and status, plus recent log lines.
/// Logs never contain speech text or keys.
#[tauri::command]
pub fn get_diagnostics(app: AppHandle, state: State<'_, AppState>) -> String {
    use tauri::Manager;
    let st = current_status(&state);
    let log_tail = app
        .path()
        .app_log_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("app.log")).ok())
        .map(|s| {
            let lines: Vec<&str> = s.lines().collect();
            lines[lines.len().saturating_sub(200)..].join("\n")
        })
        .unwrap_or_default();
    format!(
        "Easy Meeting {}\nmacOS {} ({})\nChip: {}\nVirtual mic: {}\nInput: {}\nSession: {:?}\nMode: {:?} muted={}\nLanguages: {} -> {}\nVoice: {:?} engine={:?} enrolled={}\nLast error: {:?}\n\n--- log (last 200 lines) ---\n{}",
        app.package_info().version,
        command_output("sw_vers", &["-productVersion"]),
        command_output("sw_vers", &["-buildVersion"]),
        command_output("sysctl", &["-n", "machdep.cpu.brand_string"]),
        if st.blackhole_found { "BlackHole 2ch found" } else { "not found" },
        st.input_device.as_deref().unwrap_or("none"),
        st.session,
        st.mode,
        st.muted,
        st.my_lang,
        st.their_lang,
        st.voice.source,
        st.voice.engine,
        st.voice.enrolled,
        st.last_error,
        log_tail
    )
}

/// Show or hide the subtitle overlay (FR-OVL-6).
#[tauri::command]
pub fn set_overlay_visible(app: AppHandle, visible: bool) -> AppResult<()> {
    use tauri::Manager;
    let win = app.get_webview_window("overlay").or_code(ErrorCode::Internal)?;
    if visible { win.show() } else { win.hide() }.or_code(ErrorCode::Internal)
}

/// Apply overlay window settings that live outside the webview.
pub fn apply_overlay_settings(app: &AppHandle, s: &Settings) {
    use tauri::Manager;
    let Some(win) = app.get_webview_window("overlay") else { return };
    if let Err(e) = win.set_content_protected(s.overlay.hide_from_screen_share) {
        tracing::warn!("overlay content protection: {e}");
    }
    if let Err(e) = win.set_ignore_cursor_events(s.overlay.click_through) {
        tracing::warn!("overlay click-through: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::{OutgoingMode, OutgoingRouter};

    fn router() -> OutgoingRouter {
        OutgoingRouter {
            talk_mode: Default::default(),
            talking: false,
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
        let st = build_status(
            &RuntimeStatus::default(),
            &router(),
            &VoiceSummary::default(),
            Pace::Live,
            &Default::default(),
            Default::default(),
            Default::default(),
        );
        let json = serde_json::to_string(&st).unwrap();
        assert!(json.contains("\"session\":{\"state\":\"idle\"}"));
        assert!(json.contains("\"mode\":\"voice\""));
        assert!(json.contains("\"source\":\"system\""));
        assert!(!json.contains("apiKey"));
        assert!(json.contains("\"cloudActive\":false"));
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
    fn file_stems_are_sanitized() {
        assert_eq!(safe_file_stem("easy-meeting-2026-11-26-1402"), "easy-meeting-2026-11-26-1402");
        assert_eq!(safe_file_stem("../../etc/passwd"), "etcpasswd");
        assert_eq!(safe_file_stem("///"), "easy-meeting");
    }

    #[test]
    fn settings_panes_are_system_settings_urls() {
        for p in [
            SettingsPane::Microphone,
            SettingsPane::AudioCapture,
            SettingsPane::Sound,
            SettingsPane::LanguageRegion,
            SettingsPane::SpokenContent,
        ] {
            assert!(settings_pane_url(p).starts_with("x-apple.systempreferences:"));
        }
    }
}
