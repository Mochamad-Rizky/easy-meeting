import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type OutgoingMode = "off" | "text" | "voice";
export type Lang = "id" | "en" | "ja";

export type ErrorCode =
  | "UNSUPPORTED_LANGUAGE"
  | "AUDIO_OPEN"
  | "MIC_FAILED"
  | "MIC_MISSING"
  | "INPUT_IS_VIRTUAL_MIC"
  | "MIC_FORMAT_UNSUPPORTED"
  | "MIC_NOT_ACTIVE"
  | "VIRTUAL_MIC_LOST"
  | "SESSION_START"
  | "HELPER_STOPPED"
  | "HELPER_ERROR"
  | "TRANSLATE_FAILED"
  | "VOICE_RECORDING_TOO_SHORT"
  | "VOICE_RECORDING_TOO_LONG"
  | "VOICE_SAVE_FAILED"
  | "VOICE_REJECTED"
  | "VOICE_NOT_READY"
  | "VOICE_UV_MISSING"
  | "VOICE_ENGINE_START"
  | "VOICE_ENGINE_STOPPED"
  | "VOICE_TEST_FAILED"
  | "EXPORT_FAILED"
  | "INTERNAL";

/** Every backend error: a stable code (translated in the UI) and technical detail. */
export interface AppError {
  code: ErrorCode;
  detail: string;
}

export type SessionState =
  | { state: "idle" }
  | { state: "connecting" }
  | { state: "live" }
  | { state: "failed"; error: AppError };

export type VoiceSource = "system" | "clone";
export type VoiceEngineState =
  | { state: "off" }
  | { state: "starting" }
  | { state: "needsVoice" }
  | { state: "ready" }
  | { state: "failed"; error: AppError };

export interface VoiceSummary {
  source: VoiceSource;
  engine: VoiceEngineState;
  enrolled: boolean;
  recording: boolean;
}

export interface AppStatus {
  blackholeFound: boolean;
  inputDevice: string | null;
  speakerWarning: boolean;
  session: SessionState;
  mode: OutgoingMode;
  muted: boolean;
  myLang: Lang;
  theirLang: Lang;
  lastError: AppError | null;
  voice: VoiceSummary;
  pace: Pace;
}

export type Pace = "live" | "sentence";

export type LineStatus = "partial" | "translating" | "done" | "failed" | "cancelled";

export interface TranscriptLine {
  id: number;
  direction: "me" | "them";
  original: string;
  translated: string;
  status: LineStatus;
  /** Unix time (ms) the utterance started. */
  atMs: number;
}

export const getStatus = () => invoke<AppStatus>("get_status");

export const onStatus = (cb: (s: AppStatus) => void): Promise<UnlistenFn> =>
  listen<AppStatus>("status", (e) => cb(e.payload));
export const onTranscript = (cb: (l: TranscriptLine) => void): Promise<UnlistenFn> =>
  listen<TranscriptLine>("transcript", (e) => cb(e.payload));

export const startSession = (myLang: Lang, theirLang: Lang) =>
  invoke<AppStatus>("start_session", { cfg: { myLang, theirLang } });
export const stopSession = () => invoke<AppStatus>("stop_session");
export const setMode = (mode: OutgoingMode) => invoke<AppStatus>("set_mode", { mode });
export const setMuted = (muted: boolean) => invoke<AppStatus>("set_muted", { muted });
export const cancelPlayback = () => invoke<AppStatus>("cancel_playback");
export const toggleMyLang = () => invoke<AppStatus>("toggle_my_lang");
export const exportTranscript = (markdown: string) => invoke<string>("export_transcript", { markdown });

export const LANG_LABEL: Record<Lang, string> = { id: "Indonesia", en: "Inggris", ja: "Jepang" };
export const LANG_FLAG: Record<Lang, string> = { id: "🇮🇩", en: "🇬🇧", ja: "🇯🇵" };
export const MODE_LABEL: Record<OutgoingMode, string> = { off: "Mati", text: "Teks", voice: "Suara" };

export const startVoiceEngine = () => invoke<AppStatus>("start_voice_engine");
export const setVoiceSource = (source: VoiceSource) => invoke<AppStatus>("set_voice_source", { source });
export const startVoiceRecording = () => invoke<AppStatus>("start_voice_recording");
export const cancelVoiceRecording = () => invoke<AppStatus>("cancel_voice_recording");
export const stopVoiceRecording = (script: string) => invoke<number>("stop_voice_recording", { script });
export const testVoice = (text: string, lang: Lang) => invoke<void>("test_voice", { text, lang });
export const setPace = (pace: Pace) => invoke<AppStatus>("set_pace", { pace });
export const PACE_LABEL: Record<Pace, string> = { live: "Langsung", sentence: "Per kalimat" };

export interface OverlaySettings {
  textSize: "s" | "m" | "l" | "xl";
  opacity: number;
  lines: number;
  showOriginal: boolean;
  showLatency: boolean;
  hideFromScreenShare: boolean;
  clickThrough: boolean;
  showOnSessionStart: boolean;
}

export interface Settings {
  version: number;
  myLang: Lang;
  theirLang: Lang;
  secondaryLang: Lang;
  mode: OutgoingMode;
  pace: Pace;
  voiceSource: VoiceSource;
  passthroughWhenIdle: boolean;
  uiLanguage: "auto" | "id" | "en";
  overlay: OverlaySettings;
  hotkeys: Record<string, string>;
  cloneConsentAt: string | null;
  onboardingDone: boolean;
}

export const getSettings = () => invoke<Settings>("get_settings");
export const updateSettings = (settings: Settings) => invoke<Settings>("update_settings", { settings });
export const onSettings = (cb: (s: Settings) => void): Promise<UnlistenFn> =>
  listen<Settings>("settings", (e) => cb(e.payload));
