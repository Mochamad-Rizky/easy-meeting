# M1 — Fondasi + Outgoing Cloud Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri desktop app where the user speaks Indonesian into their mic and the meeting (Zoom/Meet/Teams, via the BlackHole 2ch virtual mic) hears Japanese (or English) from Gemini Live Translate, with a live overlay showing what they said and its translation.

**Architecture:** Cargo workspace. `crates/em-core` is a pure-Rust library holding all logic that can be unit-tested without devices (PCM utils, resampling, chunking, Gemini Live protocol + session, routing state machine, output mixer, transcript assembly, secrets). `src-tauri` wires real devices (cpal), Keychain, Tauri commands/events, global shortcuts and two windows (control panel + transparent overlay). UI is React + TypeScript (Vite) in `ui/`.

**Tech Stack:** Rust 1.94, Tauri v2 (`@tauri-apps/cli` via npm), tokio, tokio-tungstenite (rustls), serde_json, base64, rubato, cpal, keyring v3 (`apple-native`), tauri-plugin-global-shortcut, React 18 + TS + Vite, vitest.

**Spec:** `docs/superpowers/specs/2026-11-25-easy-meeting-design.md` (sections 5.2, 6.4, 6.5, 6.7, 6.8, 7, 8; milestone M1 in §9).

## Global Constraints

- macOS 26+, Apple Silicon only. No Windows/Linux code paths.
- Gemini model id: `gemini-3.5-live-translate-preview`. WebSocket: `wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent`.
- Input to Gemini: PCM16 LE mono **16 kHz**, chunks of **100 ms (1600 samples)**, `mimeType: "audio/pcm;rate=16000"`. Output from Gemini: PCM16 LE mono **24 kHz**.
- API key lives only in macOS Keychain: service `easy-meeting`, account `gemini_api_key`. Never log it, never put it in a URL that is logged, never send it to the UI (UI only gets `has_api_key: bool`).
- Virtual mic device name: `BlackHole 2ch`. Without it, only Text mode is available (spec §6.4).
- Languages are BCP-47 codes; M1 supports `id`, `en`, `ja`.
- UI copy is Indonesian.
- No network requests except to the Gemini endpoint.

## Review Focus

1. **Network drop / Gemini session ends mid-sentence** → app reconnects with the resumption handle, no crash, and mic audio captured during the outage is not replayed as a late burst (stale audio > 1 s dropped). Tests in Task 4.
2. **Switching Voice → Off/Text (or pressing cancel/mute) while translation audio is playing** → translated audio stops immediately; raw mic never overlaps translated audio in Voice. Tests in Tasks 5 and 6.
3. **BlackHole missing or disappearing** → app falls back to Text mode with a clear status, never panics. Router test in Task 5; device-error path in Task 10.
4. **Invalid/revoked API key** → setup rejected → UI shows "API key ditolak", no reconnect storm (auth errors are terminal; other errors back off 1 s, 2 s, 4 s … max 30 s). Test in Task 4.
5. **Unusual mic formats** (44.1 kHz stereo, 24 kHz mono, 96 kHz) → resampled correctly to 16 kHz mono. Tests in Tasks 1–2.

---

### Task 0: Prerequisites (user action, not code)

- [ ] **Step 1:** User runs `brew install blackhole-2ch` (asks for password) and confirms "BlackHole 2ch" appears in System Settings → Sound.
- [ ] **Step 2:** Verify Keychain entry exists: `security find-generic-password -s easy-meeting -a gemini_api_key >/dev/null && echo ok` → `ok`. (Already stored during design.)

Implementation can proceed without Step 1; Task 10's manual check needs it.

---

### Task 1: Workspace scaffold + PCM utilities

**Files:**
- Create: `Cargo.toml` (workspace, members `crates/em-core`, `src-tauri`; `resolver = "2"`), `.gitignore` (`target/`, `node_modules/`, `dist/`, `.env*`, `*.wav` except `crates/em-core/tests/fixtures/*.wav`)
- Create: `crates/em-core/Cargo.toml`, `crates/em-core/src/lib.rs`, `crates/em-core/src/audio/mod.rs`, `crates/em-core/src/audio/pcm.rs`

**Interfaces:**
- Produces:
  - `em_core::audio::pcm::downmix_to_mono(interleaved: &[f32], channels: u16) -> Vec<f32>` (average of channels)
  - `em_core::audio::pcm::f32_to_i16(samples: &[f32]) -> Vec<i16>` (clamp to [-1,1], scale by 32767)
  - `em_core::audio::pcm::i16_to_f32(samples: &[i16]) -> Vec<f32>` (divide by 32768)

- [ ] **Step 1:** `git init` at repo root (spec + plan already exist; commit them in Step 6).
- [ ] **Step 2: Write failing tests** in `pcm.rs` `#[cfg(test)]`:
  - `downmix_stereo_averages`: `downmix_to_mono(&[1.0, 0.0, 0.5, 0.5], 2) == vec![0.5, 0.5]`
  - `downmix_mono_is_identity`: `downmix_to_mono(&[0.1, 0.2], 1) == vec![0.1, 0.2]`
  - `f32_to_i16_clamps`: `f32_to_i16(&[2.0, -2.0, 0.0]) == vec![32767, -32767, 0]`
  - `roundtrip_close`: for `x in [-0.5, 0.25, 0.999]`, `(i16_to_f32(&f32_to_i16(&[x]))[0] - x).abs() < 1e-3`
- [ ] **Step 3:** Run `cargo test -p em-core pcm` → FAIL (functions missing).
- [ ] **Step 4:** Implement the three functions.
- [ ] **Step 5:** Run `cargo test -p em-core pcm` → PASS.
- [ ] **Step 6:** Commit: `git add -A && git commit -m "chore: workspace scaffold, spec, plan, PCM utils"`

> `src-tauri` is created in Task 9; until then remove it from `members` or create an empty placeholder crate — implementer's choice, but the workspace must build at every commit.

---

### Task 2: Resampler + 100 ms chunker

**Files:**
- Create: `crates/em-core/src/audio/resample.rs`, `crates/em-core/src/audio/chunker.rs`

**Interfaces:**
- Consumes: nothing.
- Produces:
  - `pub struct StreamResampler` with `pub fn new(from_hz: u32, to_hz: u32) -> anyhow::Result<Self>` and `pub fn process(&mut self, mono: &[f32]) -> Vec<f32>` — streaming: accepts arbitrary-length input, buffers internally, returns whatever output is ready. `from_hz == to_hz` is a pass-through. Use `rubato` (e.g. `FastFixedIn` or `SincFixedIn`) with internal input buffering.
  - `pub struct Chunker` with `pub fn new(chunk_len: usize) -> Self`, `pub fn push(&mut self, samples: &[i16])`, `pub fn pop_chunk(&mut self) -> Option<Vec<i16>>` (exactly `chunk_len` samples).
  - `pub const GEMINI_IN_HZ: u32 = 16_000; pub const GEMINI_OUT_HZ: u32 = 24_000; pub const CHUNK_SAMPLES: usize = 1_600;` in `audio/mod.rs`.

- [ ] **Step 1: Write failing tests:**
  - `resample_48k_to_16k_length`: feed 1 s of 1 kHz sine at 48 000 Hz in 480-sample pieces, then 0.2 s of silence to flush; total output length within `16_000 ± 400`.
  - `resample_44k1_to_16k_length`: same with 44 100 Hz in 441-sample pieces → `16_000 ± 400`.
  - `resample_24k_to_48k_length`: 1 s at 24 000 → `48_000 ± 800`.
  - `resample_preserves_tone`: 48k→16k output of the 1 kHz sine has zero-crossing count within `2000 ± 40` per second (proves no gross distortion).
  - `resample_identity`: `new(16000,16000)` returns input unchanged.
  - `chunker_emits_exact_chunks`: push 4000 samples → two `pop_chunk()` return 1600-sample chunks, third returns `None`; push 0 more → still `None`; push 800 → `Some` (len 1600).
- [ ] **Step 2:** `cargo test -p em-core resample chunker` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p em-core` → PASS.
- [ ] **Step 5:** Commit `feat(core): streaming resampler and chunker`.

---

### Task 3: Gemini Live protocol (messages in/out)

**Files:**
- Create: `crates/em-core/src/gemini/mod.rs`, `crates/em-core/src/gemini/protocol.rs`

**Interfaces:**
- Produces:
  ```rust
  pub const LIVE_MODEL: &str = "models/gemini-3.5-live-translate-preview";
  pub const LIVE_ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

  pub fn setup_message(target_lang: &str, echo_target: bool, resume_handle: Option<&str>) -> String;
  pub fn audio_message(pcm16_16k: &[i16]) -> String;
  pub fn parse_server_message(raw: &str) -> Vec<LiveEvent>;

  #[derive(Debug, Clone, PartialEq)]
  pub enum LiveEvent {
      SetupComplete,
      InputTranscript { text: String, lang: Option<String> },
      OutputTranscript { text: String, lang: Option<String> },
      Audio(Vec<i16>),            // PCM16 mono 24 kHz
      TurnComplete,
      ResumptionHandle(String),
      GoAway,
      Connection(ConnState),      // emitted by the session (Task 4), never by the parser
  }
  #[derive(Debug, Clone, PartialEq)]
  pub enum ConnState { Connecting, Connected, Reconnecting { attempt: u32 }, Failed { reason: String, auth: bool } }
  ```
- Exact setup JSON (verified working against the real API on 2026-11-25, `sessionResumption` not yet verified — see Task 4):
  ```json
  {"setup":{"model":"models/gemini-3.5-live-translate-preview",
    "inputAudioTranscription":{},"outputAudioTranscription":{},
    "sessionResumption":{"handle":"<only when resuming>"},
    "generationConfig":{"responseModalities":["AUDIO"],
      "translationConfig":{"targetLanguageCode":"ja","echoTargetLanguage":false}}}}
  ```
  With no handle, send `"sessionResumption":{}`.
- Audio JSON: `{"realtimeInput":{"audio":{"data":"<base64 PCM16LE>","mimeType":"audio/pcm;rate=16000"}}}`
- Server shapes to parse (observed): `{"setupComplete":{}}`; `{"serverContent":{"inputTranscription":{"text":"Baik,","languageCode":"id"}}}`; `outputTranscription` same; `serverContent.modelTurn.parts[].inlineData.data` (base64 PCM16); `serverContent.turnComplete: true`; `{"sessionResumptionUpdate":{"newHandle":"…","resumable":true}}`; `{"goAway":{…}}`; `usageMetadata` and empty `serverContent` → no events. A transcription object without `text` → no event. Unknown/invalid JSON → empty vec (never panic).

- [ ] **Step 1: Write failing tests:**
  - `setup_contains_target_and_model`: parse `setup_message("ja", false, None)` as JSON; assert `setup.model == LIVE_MODEL`, `setup.generationConfig.translationConfig.targetLanguageCode == "ja"`, `echoTargetLanguage == false`, `setup.sessionResumption == {}`.
  - `setup_with_handle`: `setup_message("en", true, Some("h1"))` → `sessionResumption.handle == "h1"`, `echoTargetLanguage == true`.
  - `audio_message_roundtrip`: base64-decode `realtimeInput.audio.data` of `audio_message(&[1, -2, 300])` → bytes `[1,0, 254,255, 44,1]`; `mimeType == "audio/pcm;rate=16000"`.
  - `parse_transcripts`: input/output transcription samples above → `InputTranscript{text:"Baik,", lang:Some("id")}` etc.
  - `parse_audio`: modelTurn with base64 of `[0x01,0x00,0xFF,0x7F]` → `Audio(vec![1, 32767])`.
  - `parse_misc`: setupComplete, turnComplete, resumption (only when `resumable == true`), goAway.
  - `parse_ignores_noise`: `{"serverContent":{}}`, usageMetadata-only, `{"serverContent":{"inputTranscription":{"languageCode":"id"}}}`, and `"not json"` → empty vec.
- [ ] **Step 2:** `cargo test -p em-core gemini::protocol` → FAIL.
- [ ] **Step 3:** Implement with `serde_json::Value` + `base64::engine::general_purpose::STANDARD`.
- [ ] **Step 4:** → PASS.
- [ ] **Step 5:** Commit `feat(core): gemini live translate protocol`.

---

### Task 4: Gemini Live session (WebSocket, reconnect, resumption)

**Files:**
- Create: `crates/em-core/src/gemini/session.rs`
- Test: `crates/em-core/tests/live_session_mock.rs`, `crates/em-core/tests/live_translate_smoke.rs`, fixture `crates/em-core/tests/fixtures/id_sample.wav`

**Interfaces:**
- Consumes: Task 3 protocol.
- Produces:
  ```rust
  pub struct LiveConfig { pub api_key: String, pub target_lang: String, pub echo_target: bool, pub endpoint: String /* default LIVE_ENDPOINT */ }
  pub struct LiveHandle {
      pub audio_tx: tokio::sync::mpsc::Sender<Vec<i16>>,   // 100 ms chunks, 16 kHz
      pub events_rx: tokio::sync::mpsc::Receiver<LiveEvent>,
  }
  impl LiveHandle { pub async fn shutdown(self); }
  pub fn spawn_live_translate(cfg: LiveConfig) -> LiveHandle;   // must be called inside a tokio runtime
  ```
- Behavior:
  - API key is sent in the handshake header `x-goog-api-key`, not the URL. If the real server rejects header auth in the smoke test, fall back to `?key=` and make sure the URL is never logged.
  - Emits `Connection(Connecting)` → `Connection(Connected)` after `SetupComplete`.
  - `audio_tx` capacity 10 (= 1 s). Sender side uses `try_send`; when full, chunks are dropped (stale audio is never sent late). While disconnected, the session drains and discards queued audio older than 1 s.
  - Remembers the latest `ResumptionHandle`; on socket close / `GoAway` / IO error → `Reconnecting{attempt}` and reconnect with that handle after backoff 1, 2, 4, 8, 16, 30, 30… s; attempt counter resets after a successful `SetupComplete`.
  - Auth failure (HTTP 401/403 on handshake, or close code 1008, or close reason containing `API key`) → `Failed{auth:true}` and the task ends (no retries).
  - If the server rejects `sessionResumption` (close during setup with a reason mentioning it), retry without the field and stop sending it for this session.

- [ ] **Step 1: Write failing mock tests** in `live_session_mock.rs`, each spinning a local `tokio_tungstenite::accept_hdr_async` server on `127.0.0.1:0` and pointing `endpoint` at `ws://127.0.0.1:<port>`:
  - `sends_setup_first_with_header_key`: server asserts the request header `x-goog-api-key == "k"` and that the first frame parses as JSON with `setup.generationConfig.translationConfig.targetLanguageCode == "ja"`; replies `{"setupComplete":{}}`; client receives `Connection(Connected)`.
  - `forwards_audio_and_events`: after setup, client sends one chunk; server receives a `realtimeInput` frame; server sends an outputTranscription frame; client receives `OutputTranscript`.
  - `reconnects_with_resumption_handle`: server sends `sessionResumptionUpdate{newHandle:"h1",resumable:true}` then closes; second connection's setup contains `sessionResumption.handle == "h1"`; client sees `Reconnecting{attempt:1}` then `Connected`. (Make backoff injectable, e.g. `LiveConfig` field `backoff_base: Duration` defaulting to 1 s, set to 10 ms in tests.)
  - `auth_error_is_terminal`: server closes with code 1008 reason "API key not valid"; client gets `Failed{auth:true}`; no second connection within 200 ms.
  - `drops_audio_when_full`: with the server not reading, `try_send` of 50 chunks yields at most 10 accepted (assert on `try_send` results).
- [ ] **Step 2:** `cargo test -p em-core --test live_session_mock` → FAIL.
- [ ] **Step 3:** Implement `session.rs`.
- [ ] **Step 4:** → PASS.
- [ ] **Step 5: Smoke test against the real API** (`#[ignore]`): generate fixture once with `say -v Damayanti -o crates/em-core/tests/fixtures/id_sample.wav --data-format=LEI16@16000 "Baik, terima kasih atas waktunya. Saya akan mengirimkan dokumennya besok pagi."`. Test `live_translate_id_to_ja` reads the key with `security find-generic-password -s easy-meeting -a gemini_api_key -w`, streams the WAV in real-time 100 ms chunks plus 2 s silence, and asserts within 20 s: at least one `OutputTranscript` with `lang == Some("ja")` and ≥ 1 s of `Audio`. Run `cargo test -p em-core --test live_translate_smoke -- --ignored --nocapture` → PASS. Record in the commit message whether header auth and `sessionResumption` were accepted.
- [ ] **Step 6:** Commit `feat(core): gemini live session with reconnect`.

---

### Task 5: Outgoing router (mode state machine)

**Files:**
- Create: `crates/em-core/src/router.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
  #[serde(rename_all = "lowercase")]
  pub enum OutgoingMode { Off, Text, Voice }
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub struct Routing { pub mic_to_output: bool, pub mic_to_gemini: bool, pub translation_to_output: bool }
  #[derive(Debug, Clone)]
  pub struct OutgoingRouter { pub mode: OutgoingMode, pub muted: bool, pub my_lang: String, pub their_lang: String, pub blackhole_available: bool }
  impl OutgoingRouter {
      pub fn decide(&self) -> Routing;
      pub fn effective_mode(&self) -> OutgoingMode;
      /// returns true when the caller must cancel queued translation audio
      pub fn set_mode(&mut self, mode: OutgoingMode) -> bool;
      pub fn set_muted(&mut self, muted: bool) -> bool;
  }
  ```

- [ ] **Step 1: Write failing table test** `routing_table` (precedence top to bottom):

  | condition | mic_to_output | mic_to_gemini | translation_to_output | effective_mode |
  |---|---|---|---|---|
  | muted (any mode) | false | false | false | mode as set |
  | blackhole_available = false, mode any | false | true | false | Text |
  | my_lang == their_lang | true | false | false | Off |
  | Off | true | false | false | Off |
  | Text | true | true | false | Text |
  | Voice | false | true | true | Voice |

  Plus `leaving_voice_requests_cancel`: Voice→Off returns `true`, Voice→Text `true`, Text→Voice `false`, `set_muted(true)` from Voice returns `true`.
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** `cargo test -p em-core router` PASS.
- [ ] **Step 5:** Commit `feat(core): outgoing routing state machine`.

---

### Task 6: Output mixer

**Files:**
- Create: `crates/em-core/src/audio/mixer.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Clone)] pub struct OutputMixer { /* Arc<Mutex<…>> inside */ }
  impl OutputMixer {
      pub fn new(max_buffer_samples: usize, device_hz: u32) -> Self; // passthrough cap = device_hz / 10
      pub fn push_passthrough(&self, mono: &[f32]);   // device-rate mono
      pub fn push_translation(&self, mono: &[f32]);   // device-rate mono
      pub fn cancel_translation(&self);
      pub fn translation_pending(&self) -> usize;
      /// fills an interleaved device buffer; same mono sample written to every channel
      pub fn fill(&self, out: &mut [f32], channels: u16);
  }
  ```
- Rules: output = passthrough + translation, clamped to [-1, 1]; missing samples are 0; passthrough buffer keeps at most 100 ms at device rate (older dropped — keeps passthrough latency low); translation buffer capped at `max_buffer_samples` (oldest dropped). Use `parking_lot::Mutex` with short critical sections.

- [ ] **Step 1: Write failing tests:** `fill_sums_and_clamps` (0.8 + 0.5 → 1.0), `fill_zero_when_empty`, `fill_duplicates_to_channels` (mono `[0.1,0.2]`, channels 2 → `[0.1,0.1,0.2,0.2]`), `cancel_clears_only_translation`, `passthrough_capped` (`new(480_000, 48_000)`, push 1 s at 48 kHz → `passthrough_pending() <= 4800`; add `pub fn passthrough_pending(&self) -> usize`).
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(core): output mixer`.

---

### Task 7: Transcript builder

**Files:**
- Create: `crates/em-core/src/transcript.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)] #[serde(rename_all = "lowercase")]
  pub enum Direction { Me, Them }
  #[derive(Debug, Clone, PartialEq, serde::Serialize)] #[serde(rename_all = "camelCase")]
  pub struct TranscriptLine { pub id: u64, pub direction: Direction, pub original: String, pub translated: String, pub is_final: bool }
  pub struct TranscriptBuilder;
  impl TranscriptBuilder {
      pub fn new(direction: Direction) -> Self;
      pub fn on_event(&mut self, ev: &LiveEvent, now: std::time::Instant) -> Option<TranscriptLine>;
      pub fn tick(&mut self, now: std::time::Instant) -> Option<TranscriptLine>;
  }
  pub const LINE_IDLE_CLOSE: std::time::Duration = std::time::Duration::from_millis(1500);
  ```
- (Final fix #1: ids come from a process-wide counter, unique across sessions.) Rules: `InputTranscript` appends to `original`, `OutputTranscript` appends to `translated` (both concatenated verbatim — Gemini fragments include their own leading spaces), each returns the updated line with `is_final=false`. `TurnComplete`, or `tick` with no fragment for ≥ `LINE_IDLE_CLOSE`, returns the line with `is_final=true` and starts a new line with `id + 1`. Closing an empty line returns `None`. Other events → `None`.

- [ ] **Step 1: Write failing tests:** `appends_fragments` (inputs "Baik, terima kasih atas" + " waktunya." → original "Baik, terima kasih atas waktunya."; outputs "はい、"+"お時間をありがとう" → translated "はい、お時間をありがとう"), `turn_complete_finalizes_and_new_id`, `idle_tick_finalizes` (tick at +1499 ms → None, +1500 ms → final), `empty_close_is_none`.
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(core): transcript builder`.

---

### Task 8: Secrets

**Files:**
- Create: `crates/em-core/src/secrets.rs`

**Interfaces:**
- Produces:
  ```rust
  pub trait SecretStore: Send + Sync {
      fn get(&self) -> anyhow::Result<Option<String>>;
      fn set(&self, value: &str) -> anyhow::Result<()>;
      fn delete(&self) -> anyhow::Result<()>;
  }
  pub struct KeychainSecret { service: String, account: String }
  impl KeychainSecret { pub fn gemini() -> Self; /* service "easy-meeting", account "gemini_api_key" */ }
  pub struct MemorySecret(parking_lot::Mutex<Option<String>>); // for tests
  pub fn mask(key: &str) -> String; // first 6 + "…" + last 3; keys shorter than 12 → "••••"
  ```
- `KeychainSecret` uses `keyring` v3 with feature `apple-native`; `NoEntry` maps to `Ok(None)`.

- [ ] **Step 1: Write failing tests:** `memory_roundtrip`, `mask_long` (`mask("FAKEKEY1234567890xyz") == "FAKEKE…xyz"`), `mask_short` → `"••••"`. Plus `#[ignore] keychain_reads_existing_entry`: `KeychainSecret::gemini().get()` returns `Some(k)` with `k.len() > 20` (do not print it).
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** `cargo test -p em-core secrets` PASS and `cargo test -p em-core secrets -- --ignored` PASS.
- [ ] **Step 5:** Commit `feat(core): keychain secret store`.

---

### Task 9: Tauri app shell — two windows, status & API-key commands

**Files:**
- Create: `package.json` (scripts: `dev` = `vite`, `build` = `tsc && vite build`, `tauri` = `tauri`, `test` = `vitest run`), `vite.config.ts` (root `ui/`, outDir `../dist`), `tsconfig.json`, `ui/index.html`, `ui/src/main.tsx`, `ui/src/lib/api.ts`, `ui/src/ControlPanel.tsx`, `ui/src/Overlay.tsx`, `ui/src/styles.css`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/Info.plist`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`

**Interfaces:**
- Consumes: `KeychainSecret`, `mask`.
- Produces (Rust → TS contract, camelCase JSON):
  ```rust
  #[derive(Serialize, Clone)] #[serde(rename_all = "camelCase")]
  pub struct AppStatus {
      pub has_api_key: bool,
      pub api_key_masked: Option<String>,
      pub blackhole_found: bool,
      pub input_device: Option<String>,
      pub speaker_warning: bool,          // default output looks like built-in speakers
      pub session: SessionState,
      pub mode: OutgoingMode,             // effective mode
      pub muted: bool,
      pub my_lang: String,
      pub their_lang: String,
      pub last_error: Option<String>,
  }
  #[derive(Serialize, Clone)] #[serde(tag = "state", rename_all = "camelCase")]
  pub enum SessionState { Idle, Connecting, Live, Reconnecting { attempt: u32 }, Failed { reason: String } }
  ```
  Commands (this task): `get_status() -> AppStatus`, `set_api_key(key: String) -> AppStatus` (trim, reject empty), `clear_api_key() -> AppStatus`.
  Events: `"status"` (AppStatus), `"transcript"` (TranscriptLine) — emitted to all windows.
  TS (`ui/src/lib/api.ts`): typed wrappers `getStatus()`, `setApiKey(k)`, `clearApiKey()`, `onStatus(cb)`, `onTranscript(cb)` mirroring the Rust types.
- Windows in `tauri.conf.json`: `main` (720×560, title "Easy Meeting"), `overlay` (900×160, `transparent: true`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: true`, `visibleOnAllWorkspaces: true`); `app.macOSPrivateApi: true`. `ui/src/main.tsx` renders `<Overlay/>` when `getCurrentWindow().label === "overlay"`, else `<ControlPanel/>`.
- `Info.plist`: `NSMicrophoneUsageDescription` = "Easy Meeting mendengarkan mikrofon untuk menerjemahkan ucapan Anda."
- Bundle identifier: `dev.easymeeting.app`.

- [ ] **Step 1:** `npm create`-free setup: `npm i react react-dom @tauri-apps/api @tauri-apps/plugin-global-shortcut` and `npm i -D @tauri-apps/cli vite @vitejs/plugin-react typescript @types/react @types/react-dom vitest`.
- [ ] **Step 2: Write failing Rust test** in `commands.rs` for a pure helper `fn build_status(secret: &dyn SecretStore, …) -> AppStatus`: with `MemorySecret` holding `"FAKEKEY1234567890xyz"` → `has_api_key == true`, `api_key_masked == Some("FAKEKE…xyz")`, and the serialized JSON does **not** contain `"FAKEKEY1234567890xyz"`.
- [ ] **Step 3:** FAIL → implement shell, commands, and a ControlPanel showing the status + API-key field (password input; after save shows masked value) → PASS.
- [ ] **Step 4:** `npm run tauri dev` launches both windows; overlay is transparent and stays on top of Zoom. Control panel shows the masked API key (first 6 chars + "…" + last 3).
- [ ] **Step 5:** Commit `feat(app): tauri shell with status and api key`.

---

### Task 10: Audio I/O + outgoing session wiring

**Files:**
- Create: `src-tauri/src/audio_io.rs`, `src-tauri/src/outgoing.rs`
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/state.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Tasks 1–8.
- Produces:
  - `audio_io::find_output_device(name_contains: &str) -> Option<cpal::Device>`; `audio_io::default_input() -> anyhow::Result<cpal::Device>`; `audio_io::is_speaker_output() -> bool` (default output name contains "Speakers" or "Speaker").
  - `outgoing::OutgoingSession::start(app: AppHandle, cfg: SessionConfig, router: Arc<Mutex<OutgoingRouter>>, mixer: OutputMixer, api_key: String) -> anyhow::Result<OutgoingSession>`; `OutgoingSession::stop(self)`.
  - `#[derive(Deserialize)] #[serde(rename_all = "camelCase")] pub struct SessionConfig { pub my_lang: String, pub their_lang: String }`
  - Commands: `start_session(cfg: SessionConfig) -> AppStatus`, `stop_session() -> AppStatus`, `set_mode(mode: OutgoingMode) -> AppStatus`, `set_muted(muted: bool) -> AppStatus`, `cancel_playback() -> AppStatus`, `toggle_my_lang() -> AppStatus` (id ↔ en; no session restart — the Gemini target is `their_lang` and the source is auto-detected; the router re-evaluates `my_lang == their_lang`).
- Data flow (per spec §6.4):
  - Mic cpal callback → `downmix_to_mono` → (a) if `routing.mic_to_output`: `mixer.push_passthrough` (resampled mic-rate → device-rate); (b) if `routing.mic_to_gemini`: resample → 16 kHz → `f32_to_i16` → `Chunker` → `audio_tx.try_send`. The callback must never block or allocate unboundedly; hand samples to a tokio task through a bounded channel.
  - Gemini events task: `Audio` → if `routing.translation_to_output` → `i16_to_f32` → resample 24 kHz → device rate → `mixer.push_translation`; transcripts → `TranscriptBuilder(Direction::Me)` → emit `"transcript"`; `Connection(_)` → update `SessionState` and emit `"status"`; `Failed{auth:true}` → `last_error = "API key ditolak"`. A 250 ms interval calls `builder.tick`.
  - BlackHole output stream (cpal) callback → `mixer.fill`. If BlackHole is not found, no output stream is opened and the router has `blackhole_available = false`. If the output stream errors mid-session (device removed), set `blackhole_available = false`, emit status with `last_error = "BlackHole terputus — mode Teks"`, keep the Gemini session.
  - When a router setter returns `true`, call `mixer.cancel_translation()`.
  - `start_session` with no API key → error "API key Gemini belum diisi".
- [ ] **Step 1: Write failing test** for a pure helper extracted from the wiring: `outgoing::route_mic_block(routing: Routing, block: &[f32]) -> (Option<Vec<f32>>, Option<Vec<f32>>)` returning (to_output, to_gemini) — assert per the Task 5 table for Voice/Text/Off.
- [ ] **Step 2:** FAIL → implement helper + wiring → PASS.
- [ ] **Step 3: Manual check (needs Task 0):** `npm run tauri dev`, start session (id → ja), Voice mode. In QuickTime → New Audio Recording, pick input "BlackHole 2ch", record while saying "Selamat pagi, terima kasih sudah bergabung." Playback contains Japanese speech and **no** Indonesian. Switch to Text, repeat → recording contains your raw Indonesian voice; overlay shows Japanese text. Switch to Off → raw voice, no overlay translation.
- [ ] **Step 4:** Commit `feat(app): outgoing cloud translation to BlackHole`.

---

### Task 11: Overlay + control panel UI + global shortcuts

**Files:**
- Create: `ui/src/lib/transcript.ts`, `ui/src/lib/transcript.test.ts`, `src-tauri/src/shortcuts.rs`
- Modify: `ui/src/Overlay.tsx`, `ui/src/ControlPanel.tsx`, `ui/src/styles.css`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 9/10 commands and events.
- Produces: `applyLine(lines: TranscriptLine[], line: TranscriptLine, max = 3): TranscriptLine[]` — replaces the line with the same `id`+`direction` in place, else appends; keeps the last `max`.
- Shortcuts (registered in Rust via `tauri-plugin-global-shortcut`): `Cmd+Shift+1` Off, `Cmd+Shift+2` Text, `Cmd+Shift+3` Voice, `Cmd+Shift+M` toggle mute, `Cmd+Shift+X` cancel playback, `Cmd+Shift+L` toggle my language id↔en. Each emits `"status"` after acting.
- Overlay layout (spec §7.1): per line — label "Saya" + flag, original small (opacity 0.7), translation large; footer: live dot (green Live / amber Reconnecting / red Failed), `id→ja`, mode label ("Mati" / "Teks" / "Suara"), muted badge "Bisu". Background `rgba(0,0,0,0.55)`, rounded, draggable via `data-tauri-drag-region`.
- Control panel (spec §7.2, M1 subset): API key field; "Bahasa saya" (id/en) and "Bahasa mereka" (ja/en/id) selects; Start/Stop button; mode segmented control (Mati / Teks / Suara); mute toggle; status rows: BlackHole (✓ / "Belum terpasang — jalankan `brew install blackhole-2ch`"), mic device, speaker warning "Pakai headphone supaya suara mereka tidak ikut diterjemahkan"; scrollback of all transcript lines with "Export .md" button (saves via a `export_transcript(path: String, markdown: String)` command; the markdown is built in TS as `**Saya:** original\n> translated` per line).

- [ ] **Step 1: Write failing vitest** `transcript.test.ts`: `updates_in_place` (same id → replaced), `appends_new`, `keeps_last_three` (4 lines → ids 2,3,4).
- [ ] **Step 2:** `npm test` → FAIL → implement → PASS.
- [ ] **Step 3:** Implement overlay, panel, shortcuts.
- [ ] **Step 4: Manual check:** in a real Zoom test meeting (zoom.us/test) with mic = "BlackHole 2ch": speak Indonesian, overlay updates live; each shortcut works while Zoom is focused; Voice→Off via `Cmd+Shift+1` stops Japanese audio immediately.
- [ ] **Step 5:** Commit `feat(ui): overlay, control panel, global shortcuts`.

---

### Task 12: End-to-end verification

- [ ] **Step 1:** `cargo test --workspace` → all PASS; `cargo clippy --workspace -- -D warnings` → clean; `npm test` → PASS.
- [ ] **Step 2:** `cargo test -p em-core -- --ignored` → smoke + keychain PASS.
- [ ] **Step 3:** `grep -rnF "$(security find-generic-password -s easy-meeting -a gemini_api_key -w)" --exclude-dir=target --exclude-dir=node_modules . ; git log -p | grep -cF "$(security find-generic-password -s easy-meeting -a gemini_api_key -w)"` → no matches and `0` (key never committed).
- [ ] **Step 4:** Latency check: with the overlay visible, speak a 3-second sentence; Japanese audio in the BlackHole recording starts ≤ 3 s after you start speaking (spec §8). Note the measured value in the README.
- [ ] **Step 5:** Write `README.md`: setup (BlackHole, API key, permissions), how to select "BlackHole 2ch" in Zoom/Meet/Teams, shortcuts table, known limits (cloud only in M1, voice similarity varies, preview model).
- [ ] **Step 6:** Commit `docs: README and M1 verification`.
