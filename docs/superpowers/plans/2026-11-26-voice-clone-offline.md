# Voice Clone Offline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Translated speech in Voice mode can use the user's own cloned voice, synthesized locally by Qwen3-TTS (mlx-audio) from Gemini Live Translate's translated text.

**Architecture:** Python sidecar (HTTP on localhost) wraps mlx-audio Qwen3-TTS. `em-core` gains a sentence buffer, a clone-TTS HTTP client and a cancellable synth queue; `src-tauri` gains sidecar lifecycle, enrollment recording (tapping the existing engine mic) and routing of clone audio into the mixer.

**Tech Stack:** Python 3.12 + uv + mlx-audio 0.6.8 (model `mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit`); Rust reqwest (rustls, stream), hound; React.

**Spec:** `docs/superpowers/specs/2026-11-25-easy-meeting-design.md` §11.

## Global Constraints
- Sidecar binds 127.0.0.1 only; voice data never leaves the Mac.
- PCM from sidecar: 16-bit LE mono 24 000 Hz (same as Gemini output → reuse resampler path).
- Clone engine unavailable ⇒ fall back to Gemini audio, never silence.
- UI copy Indonesian.

## Review Focus
1. Sidecar not installed / still downloading / crashed mid-meeting → Gemini audio continues, status explains.
2. Cancel while a sentence is being synthesized → audio stops now; queued sentences dropped.
3. Long run-on translation without punctuation → flushed by 600 ms idle or turnComplete, never stuck.
4. Re-enrollment while a session runs → new reference used for the next sentence, no crash.
5. Japanese full-width punctuation and English `.?!` both split sentences; numbers like "3.5" do not.

### Task 1: Sentence buffer (`crates/em-core/src/voice/sentence.rs`)
- Produces: `SentenceBuffer::new()`, `push(&mut self, fragment: &str, now: Instant) -> Vec<String>`, `flush(&mut self) -> Option<String>`, `tick(&mut self, now: Instant) -> Option<String>`; `pub const SENTENCE_IDLE_FLUSH: Duration = 600ms`.
- Rules: split after `。．！？!?` always; after `.` only when followed by whitespace/end and not between digits; trimmed, empty dropped.
- Tests: `splits_japanese`, `splits_english_not_decimals`, `keeps_partial_until_flush`, `idle_tick_flushes`.

### Task 2: Clone TTS client (`crates/em-core/src/voice/client.rs`)
- Produces: `CloneClient::new(base_url: String)`, `async fn health(&self) -> anyhow::Result<bool>`, `async fn set_voice(&self, wav_path: &Path, ref_text: &str) -> anyhow::Result<()>`, `async fn synthesize(&self, text: &str, lang: &str, on_chunk: impl FnMut(Vec<i16>) -> bool) -> anyhow::Result<()>` (stop early when `on_chunk` returns false). Handles odd byte splits across HTTP chunks.
- Tests (mock TCP HTTP server): `synthesize_streams_pcm_across_odd_chunks`, `synthesize_stops_when_callback_false`, `health_false_on_error_status`.

### Task 3: Cancellable synth queue (`crates/em-core/src/voice/queue.rs`)
- Produces: `CloneQueue::spawn(client: CloneClient, lang: String, out: mpsc::UnboundedSender<Vec<i16>>) -> CloneQueue`; `fn say(&self, sentence: String)`; `fn cancel(&self)` (bumps epoch: drops queued + stops current via callback); `fn set_lang(&self, lang)`.
- Tests: `speaks_in_order`, `cancel_drops_queue_and_current`.

### Task 4: Sidecar (`sidecar/voice/`)
- `pyproject.toml` (requires-python >=3.12, deps mlx-audio==0.6.8, soundfile, numpy), `server.py` (args `--port 0 --model`, prints `READY <port>` after model load + optional warm-up), `test_server.py` (pure helpers: `pcm16_bytes(float array)` clipping; `lang_name("ja") == "japanese"`).
- Verify: `uv run --project sidecar/voice python -m pytest -q` passes; manual curl `/tts` returns PCM.

### Task 5: App wiring (`src-tauri`)
- `voice_sidecar.rs`: spawn `uv run --project <repo>/sidecar/voice python server.py --port 0`, parse `READY <port>`, kill on drop; status enum `VoiceEngineState { Off, Starting, Ready, Failed{reason} }` exposed in `AppStatus.voiceEngine` + `AppStatus.voiceSource` + `AppStatus.voiceEnrolled`.
- Router: `VoiceSource { Gemini, Clone }` stored in AppState; events task: if Clone && ready → Gemini Audio dropped, OutputTranscript → SentenceBuffer → CloneQueue; queue output → resample 24k→device → mixer (gate-checked). Cancel paths call `queue.cancel()`.
- Enrollment: engine mic tap `recorder` (Arc<Mutex<Option<Vec<f32>>>>); commands `start_voice_recording`, `stop_voice_recording(script: String) -> VoiceSample { seconds }` (writes 24 kHz WAV + txt; rejects < 5 s), `set_voice_source(source)`, `start_voice_engine`, `test_voice(text, lang)` (synth → temp wav → `afplay`).
- Tests: pure `choose_audio_source(source, engine_ready) -> AudioSource` and `validate_sample(seconds)`.

### Task 6: UI "Suara Saya" card + README
- Card: engine status + "Aktifkan" button; script picker (English/Indonesia) with text shown; record/stop with timer; test box; source toggle "Suara Gemini / Suara saya". Overlay footer shows "🎙 clone" when active.
- vitest for `ENROLL_SCRIPTS` lengths and a `formatSeconds` helper.
