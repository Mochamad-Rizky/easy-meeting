import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type OutgoingMode = "off" | "text" | "voice";
export type Lang = "id" | "en" | "ja";

export type SessionState =
  | { state: "idle" }
  | { state: "connecting" }
  | { state: "live" }
  | { state: "reconnecting"; attempt: number }
  | { state: "failed"; reason: string };

export type VoiceSource = "gemini" | "clone";
export type VoiceEngineState =
  | { state: "off" }
  | { state: "starting" }
  | { state: "needsVoice" }
  | { state: "ready" }
  | { state: "failed"; reason: string };

export interface VoiceSummary {
  source: VoiceSource;
  engine: VoiceEngineState;
  enrolled: boolean;
  recording: boolean;
}

export interface AppStatus {
  hasApiKey: boolean;
  apiKeyMasked: string | null;
  blackholeFound: boolean;
  inputDevice: string | null;
  speakerWarning: boolean;
  session: SessionState;
  mode: OutgoingMode;
  muted: boolean;
  myLang: Lang;
  theirLang: Lang;
  lastError: string | null;
  voice: VoiceSummary;
}

export interface TranscriptLine {
  id: number;
  direction: "me" | "them";
  original: string;
  translated: string;
  isFinal: boolean;
}

export const getStatus = () => invoke<AppStatus>("get_status");
export const setApiKey = (key: string) => invoke<AppStatus>("set_api_key", { key });
export const clearApiKey = () => invoke<AppStatus>("clear_api_key");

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
