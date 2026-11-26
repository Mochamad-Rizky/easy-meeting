//! Outgoing pipeline. Local by default:
//! mic → Apple dictation (helper) → Apple Translation → clone voice or system voice → BlackHole.
//! Each stage can use a cloud provider instead (FR-PRV), and a speech-to-speech provider can
//! replace the whole chain. Every cloud failure falls back to the local stage.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use em_core::apple::helper::{AppleHelper, SpeechEvent};
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::i16_to_f32;
use em_core::audio::resample::StreamResampler;
use em_core::audio::CLONE_OUT_HZ;
use em_core::error::{AppError, ErrorCode};
use em_core::provider::live::{spawn_live_translate, ConnState, LiveConfig, LiveEvent};
use em_core::provider::tts::{TtsFailure, TtsQueue, TTS_HZ};
use em_core::provider::Stage;
use em_core::router::{OutgoingRouter, Routing};
use em_core::transcript::{next_line_id, now_ms, Direction, LineStatus, TranscriptLine};
use em_core::voice::queue::CloneQueue;
use parking_lot::Mutex;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, oneshot};

use crate::commands::publish;
use crate::engine::{AudioEngine, AudioSink};
use crate::state::{AppState, SessionState};
use crate::voice::{choose_audio_source, AudioSource};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    pub my_lang: String,
    pub their_lang: String,
}

/// Split one mic block into (to virtual-mic output, to the translator).
/// With push-to-talk released the translator gets silence of the same length, never the room.
pub fn route_mic_block(routing: Routing, block: &[f32]) -> (Option<Vec<f32>>, Option<Vec<f32>>) {
    let to_translator =
        routing
            .mic_to_translator
            .then(|| if routing.translator_silent { vec![0.0; block.len()] } else { block.to_vec() });
    (routing.mic_to_output.then(|| block.to_vec()), to_translator)
}

/// Apple dictation gives no punctuation for Indonesian; a final period keeps
/// Apple Translate's Japanese polite instead of casual.
pub fn with_terminal_period(text: &str) -> String {
    let t = text.trim();
    if t.ends_with(['.', '?', '!', '。', '？', '！']) {
        t.to_string()
    } else {
        format!("{t}.")
    }
}

pub fn speech_locale(lang: &str) -> &'static str {
    match lang {
        "id" => "id-ID",
        "ja" => "ja-JP",
        _ => "en-US",
    }
}

/// Dev layout: helper built with `swift build -c release --package-path apple-helper`.
pub fn helper_path() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../apple-helper/.build/release/EasyMeetingApple"))
}

fn audio_source(state: &AppState) -> AudioSource {
    let v = state.voice.lock();
    choose_audio_source(v.source, v.engine_ready())
}

/// Speaks a finished translation with the chosen voice.
#[derive(Clone)]
struct Speaker {
    app: AppHandle,
    helper: Arc<AppleHelper>,
    clone_tx: mpsc::UnboundedSender<Vec<i16>>,
    tts_failed: mpsc::UnboundedSender<TtsFailure>,
}

impl Speaker {
    fn speak(&self, text: String) {
        let state = self.app.state::<AppState>();
        let their_lang = state.router.lock().their_lang.clone();
        if self.cloud(&text, &their_lang, &state) {
            return;
        }
        match audio_source(&state) {
            AudioSource::Clone => {
                let client = state.voice.lock().client.clone();
                let mut q = state.clone_queue.lock();
                if q.is_none() {
                    if let Some(c) = client {
                        *q = Some(CloneQueue::spawn(c, their_lang.clone(), self.clone_tx.clone()));
                    }
                }
                match q.as_ref() {
                    Some(q) => {
                        q.set_lang(their_lang);
                        q.say(text);
                    }
                    None => {
                        drop(q);
                        self.system(text, &their_lang, &state);
                    }
                }
            }
            AudioSource::System => self.system(text, &their_lang, &state),
        }
    }

    fn system(&self, text: String, lang: &str, state: &AppState) {
        let id = self.helper.speak(&text, lang);
        state.system_speech.lock().insert(id);
    }

    /// Queue `text` on the chosen cloud voice; false when no cloud voice is usable.
    fn cloud(&self, text: &str, lang: &str, state: &AppState) -> bool {
        let ps = state.settings.lock().providers.clone();
        let Some(ep) = state.providers.endpoint(&ps, &ps.out_tts, Stage::Tts) else {
            *state.tts_queue.lock() = None;
            return false;
        };
        *state.providers.usage.lock().tts_chars.entry(ep.id.clone()).or_default() += text.chars().count() as u64;
        let mut slot = state.tts_queue.lock();
        let q = slot.get_or_insert_with(|| TtsQueue::spawn(ep, self.clone_tx.clone(), self.tts_failed.clone()));
        q.say(text.to_string(), lang.to_string());
        true
    }
}

/// A finished dictation result waiting for translation.
struct Utterance {
    id: u64,
    at: u64,
    text: String,
    source: String,
    target: String,
    epoch: u64,
    final_at: std::time::Instant,
}

/// Translates utterances one at a time so speech never comes out of order, keeping the
/// last few originals as context for LLM translators (FR-PRV-12).
async fn translate_worker(
    app: AppHandle,
    helper: Arc<AppleHelper>,
    speaker: Speaker,
    mut rx: mpsc::UnboundedReceiver<Utterance>,
) {
    let mut context: std::collections::VecDeque<String> = Default::default();
    while let Some(u) = rx.recv().await {
        let state = app.state::<AppState>();
        let keep = state.settings.lock().providers.context_utterances as usize;
        let ctx: Vec<String> = context.iter().cloned().collect();
        match crate::providers::translate_text(&app, &helper, &u.text, &u.source, &u.target, &ctx).await {
            Ok(translated) => {
                let ms = u.final_at.elapsed().as_millis().min(u32::MAX as u128) as u32;
                state.latency.lock().record(em_core::metrics::Span::Translate, ms);
                let current = state.cancel_epoch.load(Ordering::SeqCst) == u.epoch;
                let to_output = state.router.lock().decide().translation_to_output;
                let status = if current { LineStatus::Done } else { LineStatus::Cancelled };
                let line =
                    TranscriptLine::new(u.id, Direction::Me, u.text.clone(), u.at).with(status, translated.clone());
                let _ = app.emit("transcript", &line);
                if current && to_output {
                    *state.awaiting_audio.lock() = Some(u.final_at);
                    speaker.speak(translated);
                }
            }
            Err(e) => {
                tracing::warn!("translate failed: {e}");
                let line = TranscriptLine::new(u.id, Direction::Me, u.text.clone(), u.at).with(LineStatus::Failed, "");
                let _ = app.emit("transcript", &line);
                state.runtime.lock().last_error = Some(AppError::new(ErrorCode::TranslateFailed, e));
                publish(&app, &state);
            }
        }
        context.push_back(u.text);
        while context.len() > keep {
            context.pop_front();
        }
    }
}

/// Speech-to-speech session (e.g. Gemini Live) replacing dictation, translation and speech.
/// While it is connecting or reconnecting, mic audio goes to the local pipeline instead, and a
/// permanent failure switches to the local pipeline for the rest of the session (FR-PRV-8, AG4).
fn start_live(
    app: &AppHandle,
    cfg: &SessionConfig,
    engine: &AudioEngine,
    helper: Arc<AppleHelper>,
    audio_tx: mpsc::UnboundedSender<Vec<i16>>,
) -> Option<tauri::async_runtime::JoinHandle<()>> {
    let state = app.state::<AppState>();
    let ps = state.settings.lock().providers.clone();
    let ep = state.providers.endpoint(&ps, &ps.out_s2s, Stage::S2s)?;
    let key = ep.key.clone()?;
    let mut handle = spawn_live_translate(LiveConfig::new(key, ep.s2s_model.clone(), cfg.their_lang.clone()));
    let live_sink = crate::engine::Sink::Live(handle.audio_tx.clone());
    let local_sink = crate::engine::Sink::Helper(helper);
    state.runtime.lock().live_provider = Some(ep.name.clone());
    let sink = engine.sink.clone();
    let app = app.clone();
    Some(tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut line_id = next_line_id();
        let mut at: Option<u64> = None;
        let (mut original, mut translated) = (String::new(), String::new());
        let mut turn_epoch = state.cancel_epoch.load(Ordering::SeqCst);
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
        loop {
            let private = || state.settings.lock().providers.private_mode;
            let ev = tokio::select! {
                ev = handle.events_rx.recv() => match ev { Some(ev) => ev, None => break },
                _ = tick.tick() => {
                    // Private mode turned on: the command already rerouted the mic; end the session.
                    if private() { break } else { continue }
                }
            };
            match ev {
                LiveEvent::InputTranscript { text, .. } | LiveEvent::OutputTranscript { text, .. }
                    if text.trim().is_empty() => {}
                LiveEvent::InputTranscript { text, .. } => {
                    original.push_str(&text);
                    let at = *at.get_or_insert_with(now_ms);
                    let status = if translated.is_empty() { LineStatus::Partial } else { LineStatus::Done };
                    let line = TranscriptLine::new(line_id, Direction::Me, original.trim().into(), at)
                        .with(status, translated.trim());
                    let _ = app.emit("transcript", &line);
                }
                LiveEvent::OutputTranscript { text, .. } => {
                    translated.push_str(&text);
                    let at = *at.get_or_insert_with(now_ms);
                    let line = TranscriptLine::new(line_id, Direction::Me, original.trim().into(), at)
                        .with(LineStatus::Done, translated.trim());
                    let _ = app.emit("transcript", &line);
                }
                LiveEvent::Audio(pcm) => {
                    // A cancel during this turn silences the rest of the turn.
                    let current = state.cancel_epoch.load(Ordering::SeqCst) == turn_epoch;
                    if current && state.router.lock().decide().translation_to_output {
                        *state.providers.usage.lock().s2s_seconds.entry(ep.id.clone()).or_default() +=
                            pcm.len() as f64 / TTS_HZ as f64;
                        let _ = audio_tx.send(pcm);
                    }
                }
                LiveEvent::TurnComplete => {
                    if !original.trim().is_empty() || !translated.trim().is_empty() {
                        let current = state.cancel_epoch.load(Ordering::SeqCst) == turn_epoch;
                        let status = if current { LineStatus::Done } else { LineStatus::Cancelled };
                        let line = TranscriptLine::new(
                            line_id,
                            Direction::Me,
                            original.trim().into(),
                            at.unwrap_or_else(now_ms),
                        )
                        .with(status, translated.trim());
                        let _ = app.emit("transcript", &line);
                        line_id = next_line_id();
                    }
                    (original, translated, at) = (String::new(), String::new(), None);
                    turn_epoch = state.cancel_epoch.load(Ordering::SeqCst);
                }
                LiveEvent::Connection(ConnState::Connected) => {
                    if private() {
                        break;
                    }
                    *sink.lock() = Some(live_sink.clone());
                    crate::providers::note_success(&app, &ep.id);
                }
                LiveEvent::Connection(ConnState::Connecting | ConnState::Reconnecting { .. }) => {
                    *sink.lock() = Some(local_sink.clone());
                }
                LiveEvent::Connection(ConnState::Failed { reason, auth }) => {
                    let code = if auth { ErrorCode::ProviderAuth } else { ErrorCode::ProviderNetwork };
                    crate::providers::note_failure(&app, &ep, &AppError::new(code, reason));
                    *sink.lock() = Some(local_sink.clone());
                    state.runtime.lock().live_provider = None;
                    publish(&app, &state);
                    break;
                }
                LiveEvent::SetupComplete | LiveEvent::ResumptionHandle(_) | LiveEvent::GoAway => {}
            }
        }
        // Ended (failure or private mode): the local pipeline carries on.
        *sink.lock() = Some(local_sink);
        state.runtime.lock().live_provider = None;
        publish(&app, &state);
    }))
}

/// Apple Translate loads its model on the first request per language pair (~0.8 s, then
/// ~0.2 s). Do that while the user is still getting ready, not on their first sentence.
pub fn prewarm_translation(helper: &Arc<AppleHelper>, source: &str, target: &str) {
    if source == target {
        return;
    }
    let (h, s, t) = (helper.clone(), source.to_string(), target.to_string());
    tauri::async_runtime::spawn(async move {
        let started = std::time::Instant::now();
        match h.translate("Halo.", &s, &t).await {
            Ok(_) => tracing::info!("translation {s}->{t} warmed up in {:?}", started.elapsed()),
            Err(e) => tracing::info!("translation warm-up {s}->{t} failed: {e}"),
        }
    });
}

/// Start dictation of participants' speech; the tap starts once it is ready.
pub fn start_subtitles(helper: &AppleHelper, their_lang: &str, pace: em_core::apple::protocol::Pace) {
    helper.start_them_speech(speech_locale(their_lang), pace);
}

/// A finished participant utterance waiting for translation into the user's language.
struct ThemUtterance {
    id: u64,
    at: u64,
    text: String,
}

/// Translates participants' speech one at a time (subtitles only, never spoken).
async fn subtitle_worker(app: AppHandle, helper: Arc<AppleHelper>, mut rx: mpsc::UnboundedReceiver<ThemUtterance>) {
    let mut context: std::collections::VecDeque<String> = Default::default();
    while let Some(u) = rx.recv().await {
        let state = app.state::<AppState>();
        let (source, target) = {
            let r = state.router.lock();
            (r.their_lang.clone(), r.my_lang.clone())
        };
        let keep = state.settings.lock().providers.context_utterances as usize;
        let ctx: Vec<String> = context.iter().cloned().collect();
        let line = TranscriptLine::new(u.id, Direction::Them, u.text.clone(), u.at);
        let line = if source == target {
            line.with(LineStatus::Done, u.text.clone())
        } else {
            match crate::providers::translate_text(&app, &helper, &u.text, &source, &target, &ctx).await {
                Ok(t) => line.with(LineStatus::Done, t),
                Err(e) => {
                    tracing::warn!("subtitle translation failed: {e}");
                    line.with(LineStatus::Failed, "")
                }
            }
        };
        let _ = app.emit("transcript", &line);
        context.push_back(u.text);
        while context.len() > keep {
            context.pop_front();
        }
    }
}

/// Retry the tap while no meeting app is playing (it may open after the session starts).
const TAP_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

pub struct OutgoingSession {
    sink: AudioSink,
    stop_tx: oneshot::Sender<()>,
    events_task: tauri::async_runtime::JoinHandle<()>,
    clone_audio_task: tauri::async_runtime::JoinHandle<()>,
    aux_tasks: Vec<tauri::async_runtime::JoinHandle<()>>,
    app: AppHandle,
}

impl OutgoingSession {
    /// Spawns the Apple helper and wires it to the persistent audio engine.
    pub fn start(
        app: AppHandle,
        cfg: SessionConfig,
        router: Arc<Mutex<OutgoingRouter>>,
        engine: &AudioEngine,
    ) -> anyhow::Result<Self> {
        let exe = helper_path();
        if !exe.is_file() {
            anyhow::bail!(
                "helper Apple belum di-build — jalankan `swift build -c release --package-path apple-helper`"
            );
        }
        let (helper, mut events) = AppleHelper::spawn(&exe, &[])?;
        let helper = Arc::new(helper);
        prewarm_translation(&helper, &cfg.my_lang, &cfg.their_lang);
        let pace = *app.state::<AppState>().pace.lock();
        helper.start_speech(speech_locale(&cfg.my_lang), pace);
        *engine.sink.lock() = Some(crate::engine::Sink::Helper(helper.clone()));
        let state = app.state::<AppState>();
        *state.helper.lock() = Some(helper.clone());

        let mixer: OutputMixer = engine.mixer.clone();
        let out_hz = engine.out_hz;

        // Clone voice, cloud TTS and speech-to-speech audio (all PCM16 24 kHz) → BlackHole.
        let (clone_tx, mut clone_rx) = mpsc::unbounded_channel::<Vec<i16>>();
        let (m2, r2, a2) = (mixer.clone(), router.clone(), app.clone());
        let clone_audio_task = tauri::async_runtime::spawn(async move {
            debug_assert_eq!(CLONE_OUT_HZ, TTS_HZ);
            let Ok(mut to_out) = StreamResampler::new(CLONE_OUT_HZ, out_hz) else { return };
            while let Some(pcm) = clone_rx.recv().await {
                if r2.lock().decide().translation_to_output {
                    a2.state::<AppState>().first_audio();
                    m2.push_translation(&to_out.process(&i16_to_f32(&pcm)));
                }
            }
        });

        // Cloud voice failed for a sentence: say it with the system voice (AG4).
        let (tts_failed, mut tts_failed_rx) = mpsc::unbounded_channel::<TtsFailure>();
        let (app_f, helper_f) = (app.clone(), helper.clone());
        let fallback_task = tauri::async_runtime::spawn(async move {
            while let Some(f) = tts_failed_rx.recv().await {
                let state = app_f.state::<AppState>();
                let ps = state.settings.lock().providers.clone();
                if let Ok(ep) = ps.endpoint(&ps.out_tts, Stage::Tts, &|i| state.providers.key(i)) {
                    crate::providers::note_failure(&app_f, &ep, &f.error);
                }
                *state.tts_queue.lock() = None;
                if state.router.lock().decide().translation_to_output {
                    let id = helper_f.speak(&f.text, &f.lang);
                    state.system_speech.lock().insert(id);
                }
            }
        });

        let speaker = Speaker { app: app.clone(), helper: helper.clone(), clone_tx: clone_tx.clone(), tts_failed };
        let (utter_tx, utter_rx) = mpsc::unbounded_channel::<Utterance>();
        let worker_task =
            tauri::async_runtime::spawn(translate_worker(app.clone(), helper.clone(), speaker.clone(), utter_rx));
        let live_task = start_live(&app, &cfg, engine, helper.clone(), clone_tx);
        let (them_tx, them_rx) = mpsc::unbounded_channel::<ThemUtterance>();
        let subtitle_task = tauri::async_runtime::spawn(subtitle_worker(app.clone(), helper.clone(), them_rx));
        if state.settings.lock().subtitles.enabled {
            prewarm_translation(&helper, &cfg.their_lang, &cfg.my_lang);
            start_subtitles(&helper, &cfg.their_lang, pace);
            state.runtime.lock().subtitles = em_core::incoming::SubtitleState::Starting;
        }
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        let session_app = app.clone();
        let events_task = tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let mut line_id = next_line_id();
            let mut line_at: Option<u64> = None;
            let mut them_id = next_line_id();
            let mut them_at: Option<u64> = None;
            let mut resamplers: HashMap<u32, StreamResampler> = HashMap::new();
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    ev = events.recv() => {
                        let Some(ev) = ev else { break };
                        match ev {
                            SpeechEvent::Partial(text) => {
                                let at = *line_at.get_or_insert_with(now_ms);
                                let line = TranscriptLine::new(line_id, Direction::Me, text, at);
                                let _ = app.emit("transcript", &line);
                            }
                            SpeechEvent::Final(text) => {
                                let id = line_id;
                                line_id = next_line_id();
                                let at = line_at.take().unwrap_or_else(now_ms);
                                let line = TranscriptLine::new(id, Direction::Me, text.clone(), at).with(LineStatus::Translating, "");
                                let _ = app.emit("transcript", &line);
                                let (source, target) = {
                                    let r = router.lock();
                                    (r.my_lang.clone(), r.their_lang.clone())
                                };
                                if source == target {
                                    continue;
                                }
                                let epoch = state.cancel_epoch.load(Ordering::SeqCst);
                                let _ = utter_tx.send(Utterance { id, at, text, source, target, epoch, final_at: std::time::Instant::now() });
                            }
                            SpeechEvent::Audio { id, samples, rate } => {
                                if !state.system_speech.lock().contains(&id) || !router.lock().decide().translation_to_output {
                                    continue;
                                }
                                let rs = resamplers.entry(rate).or_insert_with(|| {
                                    StreamResampler::new(rate, out_hz).expect("resampler")
                                });
                                state.first_audio();
                                mixer.push_translation(&rs.process(&i16_to_f32(&samples)));
                            }
                            SpeechEvent::ThemPartial(text) => {
                                let at = *them_at.get_or_insert_with(now_ms);
                                let _ = app.emit("transcript", &TranscriptLine::new(them_id, Direction::Them, text, at));
                            }
                            SpeechEvent::ThemFinal(text) => {
                                let at = them_at.take().unwrap_or_else(now_ms);
                                let line = TranscriptLine::new(them_id, Direction::Them, text.clone(), at).with(LineStatus::Translating, "");
                                let _ = app.emit("transcript", &line);
                                let _ = them_tx.send(ThemUtterance { id: them_id, at, text });
                                them_id = next_line_id();
                            }
                            SpeechEvent::SpeechDownload { stream, percent } => {
                                let mut rt = state.runtime.lock();
                                match stream {
                                    em_core::apple::protocol::Stream::Me => rt.dictation_download = Some(percent),
                                    em_core::apple::protocol::Stream::Them => {
                                        rt.subtitles = em_core::incoming::SubtitleState::Downloading { percent }
                                    }
                                }
                                drop(rt);
                                publish(&app, &state);
                            }
                            SpeechEvent::SpeechReady { stream: em_core::apple::protocol::Stream::Me } => {
                                if state.runtime.lock().dictation_download.take().is_some() {
                                    publish(&app, &state);
                                }
                            }
                            SpeechEvent::SpeechReady { stream: em_core::apple::protocol::Stream::Them } => {
                                let subs = state.settings.lock().subtitles.clone();
                                if subs.enabled {
                                    helper.start_tap(&em_core::incoming::tap_targets(&subs.source), &[]);
                                }
                            }
                            SpeechEvent::AudioApps(_) | SpeechEvent::TapStopped => {}
                            SpeechEvent::TapStarted(apps) => {
                                let mut names: Vec<String> = apps.iter().map(|a| em_core::incoming::app_name(a)).collect();
                                names.dedup();
                                state.runtime.lock().subtitles = em_core::incoming::SubtitleState::Listening { apps: names };
                                publish(&app, &state);
                            }
                            SpeechEvent::TapFailed(msg) => {
                                tracing::info!("tap: {msg}; retrying");
                                state.runtime.lock().subtitles = em_core::incoming::SubtitleState::Waiting;
                                publish(&app, &state);
                                let (app_r, helper_r) = (app.clone(), helper.clone());
                                tauri::async_runtime::spawn(async move {
                                    tokio::time::sleep(TAP_RETRY).await;
                                    let state = app_r.state::<AppState>();
                                    let subs = state.settings.lock().subtitles.clone();
                                    let still = matches!(state.runtime.lock().subtitles, em_core::incoming::SubtitleState::Waiting);
                                    if subs.enabled && still && state.helper.lock().is_some() {
                                        helper_r.start_tap(&em_core::incoming::tap_targets(&subs.source), &[]);
                                    }
                                });
                            }
                            SpeechEvent::SpeechDone { id } => {
                                state.system_speech.lock().remove(&id);
                            }
                            SpeechEvent::Error(msg) => {
                                tracing::warn!("helper: {msg}");
                                state.runtime.lock().last_error = Some(AppError::new(ErrorCode::HelperError, msg));
                                publish(&app, &state);
                            }
                            SpeechEvent::Exited => {
                                state.runtime.lock().session = SessionState::Failed { error: AppError::code(ErrorCode::HelperStopped) };
                                publish(&app, &state);
                                break;
                            }
                        }
                    }
                }
            }
        });

        let mut aux_tasks = vec![fallback_task, worker_task, subtitle_task];
        aux_tasks.extend(live_task);
        Ok(Self { sink: engine.sink.clone(), stop_tx, events_task, clone_audio_task, aux_tasks, app: session_app })
    }

    pub async fn stop(self) {
        *self.sink.lock() = None;
        let _ = self.stop_tx.send(());
        let _ = self.events_task.await;
        let state = self.app.state::<AppState>();
        if let Some(q) = state.clone_queue.lock().take() {
            q.cancel();
        }
        if let Some(q) = state.tts_queue.lock().take() {
            q.cancel();
        }
        for t in self.aux_tasks {
            t.abort();
        }
        {
            let mut rt = state.runtime.lock();
            rt.live_provider = None;
            rt.subtitles = em_core::incoming::SubtitleState::Off;
        }
        // Dropping the last Arc closes the helper's stdin; it exits on its own.
        state.helper.lock().take();
        state.system_speech.lock().clear();
        self.clone_audio_task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use em_core::router::Routing;

    fn rt(o: bool, g: bool, t: bool) -> Routing {
        Routing { mic_to_output: o, mic_to_translator: g, translation_to_output: t, translator_silent: false }
    }

    #[test]
    fn released_push_to_talk_sends_silence_not_the_room() {
        let r = Routing {
            mic_to_output: false,
            mic_to_translator: true,
            translation_to_output: true,
            translator_silent: true,
        };
        let (out, tr) = route_mic_block(r, &[0.4, -0.3]);
        assert_eq!(out, None);
        assert_eq!(tr, Some(vec![0.0, 0.0]));
    }

    #[test]
    fn route_voice_sends_only_to_translator() {
        let (out, tr) = route_mic_block(rt(false, true, true), &[0.1, 0.2]);
        assert_eq!(out, None);
        assert_eq!(tr, Some(vec![0.1, 0.2]));
    }

    #[test]
    fn route_text_sends_to_both() {
        let (out, tr) = route_mic_block(rt(true, true, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(tr, Some(vec![0.1]));
    }

    #[test]
    fn route_off_passthrough_only() {
        let (out, tr) = route_mic_block(rt(true, false, false), &[0.1]);
        assert_eq!(out, Some(vec![0.1]));
        assert_eq!(tr, None);
    }

    #[test]
    fn route_muted_drops_everything() {
        assert_eq!(route_mic_block(rt(false, false, false), &[0.1]), (None, None));
    }

    #[test]
    fn adds_period_so_apple_translate_stays_formal() {
        // Measured: unpunctuated dictation gave casual Japanese; with "." it is polite.
        assert_eq!(with_terminal_period("Baik terima kasih"), "Baik terima kasih.");
        assert_eq!(with_terminal_period("Apa kabar?"), "Apa kabar?");
        assert_eq!(with_terminal_period("Selesai!"), "Selesai!");
        assert_eq!(with_terminal_period("Sudah."), "Sudah.");
        assert_eq!(with_terminal_period("  spasi  "), "spasi.");
    }

    #[test]
    fn maps_languages_to_dictation_locales() {
        assert_eq!(speech_locale("id"), "id-ID");
        assert_eq!(speech_locale("en"), "en-US");
        assert_eq!(speech_locale("ja"), "ja-JP");
    }
}
