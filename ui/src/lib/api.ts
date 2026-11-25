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
