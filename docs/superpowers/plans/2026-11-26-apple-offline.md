# Apple Offline Pipeline (Gemini removal) — Plan

> REQUIRED SUB-SKILL: superpowers:executing-plans. Spec: design §12.

**Goal:** Replace Gemini with Apple Dictation + Apple Translation (+ Qwen3 clone / Apple system voice), fully offline.

## Global Constraints
- macOS 26+, Apple Silicon. No network at runtime except none. UI copy Indonesian.
- Helper protocol exactly as spec §12. PCM to helper: 16 kHz i16 mono, base64.

## Review Focus
1. User talks 15+ s without pausing → final still arrives (finalize on stop / max segment 12 s).
2. Cancel while translation in flight → stale translation never spoken.
3. Helper crashes or missing binary → clear status, app doesn't panic, restart on next Mulai.
4. Clone not ready → system voice used, never silence.
5. Switching my language id↔en mid-session → helper restarts speech with new locale.

### Task 1 — Swift helper core (`apple-helper/Sources/HelperCore`): `Command` decode, `Event` encode, `SilenceDetector` (RMS > 328 voice; fires once after ≥ 9600 samples silence following voice; also fires at 12 s continuous speech), pcm base64 helpers. Swift Testing tests.
### Task 2 — Helper executable: stdin loop, Speech actor (DictationTranscriber + finalize on silence), translation sessions cache, speak with cancel. Verify with a Rust-free smoke: pipe JSON + wav chunks via a Python driver → expect `final` + `translation`.
### Task 3 — em-core `apple` module: serde protocol + `AppleHelper` process client (translate futures matched by id, events channel, audio sender). Tests with a fake helper (python3 script).
### Task 4 — Remove Gemini + secrets + gate/sentence/sourcelock; transcript ids helper; router `mic_to_translator`.
### Task 5 — App: `OfflineSession` wiring, voice source `clone|system`, status/commands updates, helper lifecycle (build in beforeDevCommand).
### Task 6 — UI + README.
