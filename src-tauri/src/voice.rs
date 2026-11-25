//! Voice-clone feature: source selection, enrollment samples, sidecar process.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use em_core::voice::client::CloneClient;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::commands::publish;
use crate::state::AppState;

pub const MIN_SAMPLE_SECS: f32 = 5.0;
pub const MAX_SAMPLE_SECS: f32 = 30.0;
/// Sample rate the reference recording is stored at (model native rate).
pub const REFERENCE_HZ: u32 = 24_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceSource {
    #[default]
    Gemini,
    Clone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSource {
    Gemini,
    Clone,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum VoiceEngineState {
    #[default]
    Off,
    /// Installing packages / downloading the model / loading it.
    Starting,
    /// Model loaded but no voice recorded yet.
    NeedsVoice,
    Ready,
    Failed { reason: String },
}

/// Clone audio is used only when the user chose it and the engine can speak.
pub fn choose_audio_source(source: VoiceSource, engine_ready: bool) -> AudioSource {
    match (source, engine_ready) {
        (VoiceSource::Clone, true) => AudioSource::Clone,
        _ => AudioSource::Gemini,
    }
}

/// A pause this long between translator events starts a new utterance.
pub const UTTERANCE_GAP: Duration = Duration::from_millis(1500);

/// Keeps one voice for a whole utterance, so a sentence is never half Gemini
/// and half clone when the engine becomes ready (or fails) mid-way.
#[derive(Debug, Default)]
pub struct SourceLock {
    current: Option<AudioSource>,
    last_event: Option<Instant>,
}

impl SourceLock {
    /// Source for an audio/text event, given what the engine could do right now.
    pub fn source_for(&mut self, live: AudioSource, now: Instant) -> AudioSource {
        let new_utterance = self.current.is_none()
            || self.last_event.is_none_or(|t| now.duration_since(t) >= UTTERANCE_GAP);
        if new_utterance {
            if self.current.is_some_and(|c| c != live) {
                tracing::info!("voice source for next utterance: {live:?}");
            }
            self.current = Some(live);
        }
        self.last_event = Some(now);
        self.current.unwrap_or(live)
    }

    pub fn current(&self) -> Option<AudioSource> {
        self.current
    }

    pub fn end_turn(&mut self) {
        self.current = None;
    }
}

pub fn validate_sample(seconds: f32) -> Result<(), String> {
    if seconds < MIN_SAMPLE_SECS {
        return Err(format!("Rekaman terlalu pendek ({seconds:.1} dtk) — minimal {MIN_SAMPLE_SECS:.0} detik"));
    }
    if seconds > MAX_SAMPLE_SECS {
        return Err(format!("Rekaman terlalu panjang ({seconds:.1} dtk) — maksimal {MAX_SAMPLE_SECS:.0} detik"));
    }
    Ok(())
}

pub fn parse_ready_line(line: &str) -> Option<u16> {
    line.strip_prefix("READY ")?.trim().parse().ok()
}

/// Where the reference recording and its transcript live.
pub fn voice_dir(app: &AppHandle) -> anyhow::Result<PathBuf> {
    let dir = app.path().app_data_dir()?.join("voice");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn reference_paths(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join("reference.wav"), dir.join("reference.txt"))
}

/// Dev layout: the sidecar project sits next to src-tauri in the repo.
fn sidecar_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../sidecar/voice"))
}

fn find_uv() -> Option<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/uv"),
        PathBuf::from("/usr/local/bin/uv"),
        PathBuf::from(format!("{home}/.local/bin/uv")),
        PathBuf::from(format!("{home}/.cargo/bin/uv")),
    ];
    if let Ok(path) = std::env::var("PATH") {
        candidates.extend(path.split(':').map(|p| Path::new(p).join("uv")));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Live voice-clone state shared with the session.
#[derive(Default)]
pub struct VoiceRuntime {
    pub source: VoiceSource,
    pub engine: VoiceEngineState,
    pub client: Option<CloneClient>,
    pub enrolled: bool,
    pub recording: bool,
    child: Option<Child>,
    /// Held open for the sidecar's lifetime; if the app dies the pipe closes and
    /// the sidecar exits on its own (see `--watch-stdin`).
    stdin: Option<ChildStdin>,
}

/// The voice fields of the UI status.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSummary {
    pub source: VoiceSource,
    pub engine: VoiceEngineState,
    pub enrolled: bool,
    pub recording: bool,
}

impl VoiceRuntime {
    pub fn summary(&self) -> VoiceSummary {
        VoiceSummary { source: self.source, engine: self.engine.clone(), enrolled: self.enrolled, recording: self.recording }
    }

    pub fn engine_ready(&self) -> bool {
        self.engine == VoiceEngineState::Ready && self.client.is_some()
    }

    pub fn kill(&mut self) {
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.client = None;
        self.engine = VoiceEngineState::Off;
    }
}

fn set_engine(app: &AppHandle, engine: VoiceEngineState, client: Option<CloneClient>) {
    tracing::info!("voice engine: {engine:?}");
    let state = app.state::<AppState>();
    {
        let mut v = state.voice.lock();
        v.engine = engine;
        if client.is_some() {
            v.client = client;
        }
    }
    publish(app, &state);
}

/// Start the sidecar once; first run installs packages and downloads ~4 GB.
pub fn start_engine(app: &AppHandle, voice: &Mutex<VoiceRuntime>) -> Result<(), String> {
    let mut v = voice.lock();
    if matches!(v.engine, VoiceEngineState::Starting | VoiceEngineState::Ready | VoiceEngineState::NeedsVoice) {
        return Ok(());
    }
    let uv = find_uv().ok_or("uv tidak ditemukan — install dengan `brew install uv`")?;
    let dir = voice_dir(app).map_err(|e| e.to_string())?;
    let (wav, txt) = reference_paths(&dir);
    let mut cmd = Command::new(uv);
    cmd.current_dir(sidecar_dir())
        .args(["run", "--quiet", "python", "server.py", "--port", "0", "--watch-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(
            std::fs::File::create(dir.join("sidecar.log"))
                .map(Stdio::from)
                .unwrap_or_else(|_| Stdio::null()),
        );
    if wav.is_file() && txt.is_file() {
        cmd.arg("--voice-wav").arg(&wav).arg("--ref-text-file").arg(&txt);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Gagal menjalankan sidecar suara: {e}"))?;
    let stdout = child.stdout.take().ok_or("sidecar tanpa stdout")?;
    v.stdin = child.stdin.take();
    v.child = Some(child);
    v.engine = VoiceEngineState::Starting;
    v.enrolled = wav.is_file() && txt.is_file();
    drop(v);

    let app = app.clone();
    std::thread::Builder::new()
        .name("em-voice-sidecar".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(port) = parse_ready_line(&line) {
                    let client = CloneClient::new(format!("http://127.0.0.1:{port}"));
                    let enrolled = app.state::<AppState>().voice.lock().enrolled;
                    let st = if enrolled { VoiceEngineState::Ready } else { VoiceEngineState::NeedsVoice };
                    set_engine(&app, st, Some(client));
                }
            }
            // stdout closed: the sidecar exited.
            let state = app.state::<AppState>();
            let was_running = !matches!(state.voice.lock().engine, VoiceEngineState::Off);
            if was_running {
                state.voice.lock().client = None;
                set_engine(&app, VoiceEngineState::Failed { reason: "Mesin suara berhenti".into() }, None);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Write a mono recording (any rate) as the 24 kHz reference plus its transcript.
pub fn save_reference(dir: &Path, mono: &[f32], src_hz: u32, script: &str) -> anyhow::Result<f32> {
    let mut rs = em_core::audio::resample::StreamResampler::new(src_hz, REFERENCE_HZ)?;
    let mut out = rs.process(mono);
    out.extend(rs.process(&vec![0.0; (src_hz / 10) as usize])); // flush the filter tail
    let seconds = out.len() as f32 / REFERENCE_HZ as f32;
    validate_sample(seconds).map_err(anyhow::Error::msg)?;
    let (wav, txt) = reference_paths(dir);
    let spec = hound::WavSpec { channels: 1, sample_rate: REFERENCE_HZ, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&wav, spec)?;
    for s in em_core::audio::pcm::f32_to_i16(&out) {
        w.write_sample(s)?;
    }
    w.finalize()?;
    std::fs::write(&txt, script.trim())?;
    Ok(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_used_only_when_engine_ready() {
        assert_eq!(choose_audio_source(VoiceSource::Clone, true), AudioSource::Clone);
        assert_eq!(choose_audio_source(VoiceSource::Clone, false), AudioSource::Gemini);
        assert_eq!(choose_audio_source(VoiceSource::Gemini, true), AudioSource::Gemini);
    }

    #[test]
    fn source_locked_for_whole_utterance() {
        let mut l = SourceLock::default();
        let t = Instant::now();
        assert_eq!(l.source_for(AudioSource::Gemini, t), AudioSource::Gemini);
        // engine became ready mid-sentence: keep Gemini until the utterance ends
        assert_eq!(l.source_for(AudioSource::Clone, t + Duration::from_millis(500)), AudioSource::Gemini);
        l.end_turn();
        assert_eq!(l.source_for(AudioSource::Clone, t + Duration::from_millis(600)), AudioSource::Clone);
    }

    #[test]
    fn source_relocks_after_a_pause() {
        let mut l = SourceLock::default();
        let t = Instant::now();
        l.source_for(AudioSource::Clone, t);
        assert_eq!(l.source_for(AudioSource::Gemini, t + UTTERANCE_GAP), AudioSource::Gemini);
        assert_eq!(l.current(), Some(AudioSource::Gemini));
    }

    #[test]
    fn sample_length_rules() {
        assert!(validate_sample(4.9).is_err());
        assert!(validate_sample(5.0).is_ok());
        assert!(validate_sample(30.0).is_ok());
        assert!(validate_sample(30.1).is_err());
    }

    #[test]
    fn sidecar_dir_points_at_server() {
        assert!(sidecar_dir().join("server.py").is_file(), "{:?}", sidecar_dir());
    }

    #[test]
    fn save_reference_rejects_short_and_writes_24k() {
        let dir = std::env::temp_dir().join(format!("em-voice-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(save_reference(&dir, &vec![0.1; 48_000 * 3], 48_000, "x").is_err());
        let secs = save_reference(&dir, &vec![0.1; 48_000 * 8], 48_000, " hello ").unwrap();
        assert!((secs - 8.0).abs() < 0.3, "{secs}");
        let (wav, txt) = reference_paths(&dir);
        assert_eq!(hound::WavReader::open(&wav).unwrap().spec().sample_rate, 24_000);
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "hello");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_ready_line() {
        assert_eq!(parse_ready_line("READY 50211"), Some(50211));
        assert_eq!(parse_ready_line("Loaded speech tokenizer from x"), None);
        assert_eq!(parse_ready_line("READY nope"), None);
    }

    #[test]
    fn source_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&VoiceSource::Clone).unwrap(), "\"clone\"");
        let st = serde_json::to_string(&VoiceEngineState::Failed { reason: "x".into() }).unwrap();
        assert_eq!(st, r#"{"state":"failed","reason":"x"}"#);
    }
}
