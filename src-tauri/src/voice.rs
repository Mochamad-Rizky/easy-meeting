//! Voice-clone feature: source selection, enrollment samples, sidecar process.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use em_core::error::{AppError, AppResult, ErrorCode, OrCode};
use em_core::voice::client::CloneClient;
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::commands::publish;
use crate::state::AppState;

pub const MIN_SAMPLE_SECS: f32 = 8.0;
pub const MAX_SAMPLE_SECS: f32 = 30.0;
/// Sample rate the reference recording is stored at (model native rate).
pub const REFERENCE_HZ: u32 = 24_000;

pub use em_core::voice::VoiceSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSource {
    System,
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
    Failed {
        error: AppError,
    },
}

/// Clone audio is used only when the user chose it and the engine can speak.
pub fn choose_audio_source(source: VoiceSource, engine_ready: bool) -> AudioSource {
    match (source, engine_ready) {
        (VoiceSource::Clone, true) => AudioSource::Clone,
        _ => AudioSource::System,
    }
}

pub fn validate_sample(seconds: f32) -> AppResult<()> {
    let detail = format!("{seconds:.1}s, allowed {MIN_SAMPLE_SECS:.0}–{MAX_SAMPLE_SECS:.0}s");
    if seconds < MIN_SAMPLE_SECS {
        return Err(AppError::new(ErrorCode::VoiceRecordingTooShort, detail));
    }
    if seconds > MAX_SAMPLE_SECS {
        return Err(AppError::new(ErrorCode::VoiceRecordingTooLong, detail));
    }
    Ok(())
}

/// Per-launch secret the sidecar demands on every request (NFR-S2).
pub fn new_token() -> std::io::Result<String> {
    use std::io::Read;
    let mut buf = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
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

/// True when a reference recording and its transcript exist.
pub fn has_reference(app: &AppHandle) -> bool {
    voice_dir(app).map(|d| reference_paths(&d)).is_ok_and(|(w, t)| w.is_file() && t.is_file())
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
    pub fn with_source(source: VoiceSource) -> Self {
        Self { source, ..Default::default() }
    }

    pub fn summary(&self) -> VoiceSummary {
        VoiceSummary {
            source: self.source,
            engine: self.engine.clone(),
            enrolled: self.enrolled,
            recording: self.recording,
        }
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
pub fn start_engine(app: &AppHandle, voice: &Mutex<VoiceRuntime>) -> AppResult<()> {
    let mut v = voice.lock();
    if matches!(v.engine, VoiceEngineState::Starting | VoiceEngineState::Ready | VoiceEngineState::NeedsVoice) {
        return Ok(());
    }
    let uv = find_uv().or_code(ErrorCode::VoiceUvMissing)?;
    let dir = voice_dir(app).or_code(ErrorCode::VoiceEngineStart)?;
    let (wav, txt) = reference_paths(&dir);
    let token = new_token().or_code(ErrorCode::VoiceEngineStart)?;
    let mut cmd = Command::new(uv);
    cmd.current_dir(sidecar_dir())
        .args(["run", "--quiet", "python", "server.py", "--port", "0", "--watch-stdin", "--voice-dir"])
        .arg(&dir)
        .env("EM_VOICE_TOKEN", &token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(std::fs::File::create(dir.join("sidecar.log")).map(Stdio::from).unwrap_or_else(|_| Stdio::null()));
    if wav.is_file() && txt.is_file() {
        cmd.arg("--voice-wav").arg(&wav).arg("--ref-text-file").arg(&txt);
    }
    let mut child = cmd.spawn().or_code(ErrorCode::VoiceEngineStart)?;
    let stdout = child.stdout.take().or_code(ErrorCode::VoiceEngineStart)?;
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
                    let client = CloneClient::new(format!("http://127.0.0.1:{port}"), &token);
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
                set_engine(
                    &app,
                    VoiceEngineState::Failed { error: AppError::code(ErrorCode::VoiceEngineStopped) },
                    None,
                );
            }
        })
        .or_code(ErrorCode::VoiceEngineStart)?;
    Ok(())
}

/// Write a mono recording (any rate) as the 24 kHz reference plus its transcript.
pub fn save_reference(dir: &Path, mono: &[f32], src_hz: u32, script: &str) -> anyhow::Result<f32> {
    let mut rs = em_core::audio::resample::StreamResampler::new(src_hz, REFERENCE_HZ)?;
    let mut out = rs.process(mono);
    out.extend(rs.process(&vec![0.0; (src_hz / 10) as usize])); // flush the filter tail
    let seconds = out.len() as f32 / REFERENCE_HZ as f32;
    validate_sample(seconds)?;
    let (wav, txt) = reference_paths(dir);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: REFERENCE_HZ,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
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
        assert_eq!(choose_audio_source(VoiceSource::Clone, false), AudioSource::System);
        assert_eq!(choose_audio_source(VoiceSource::System, true), AudioSource::System);
    }

    #[test]
    fn sample_length_rules() {
        assert!(validate_sample(7.9).is_err());
        assert!(validate_sample(8.0).is_ok());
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
        let secs = save_reference(&dir, &vec![0.1; 48_000 * 9], 48_000, " hello ").unwrap();
        assert!((secs - 9.0).abs() < 0.3, "{secs}");
        let (wav, txt) = reference_paths(&dir);
        assert_eq!(hound::WavReader::open(&wav).unwrap().spec().sample_rate, 24_000);
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "hello");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tokens_are_random_hex() {
        let (a, b) = (new_token().unwrap(), new_token().unwrap());
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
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
        let st = serde_json::to_string(&VoiceEngineState::Failed { error: AppError::new(ErrorCode::Internal, "x") })
            .unwrap();
        assert_eq!(st, r#"{"state":"failed","error":{"code":"INTERNAL","detail":"x"}}"#);
    }
}
