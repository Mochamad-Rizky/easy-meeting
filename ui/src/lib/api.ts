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
  | "VOICE_MODEL_DOWNLOAD"
  | "VOICE_MODEL_REMOVE"
  | "EXPORT_FAILED"
  | "PROVIDER_AUTH"
  | "PROVIDER_QUOTA"
  | "PROVIDER_NETWORK"
  | "PROVIDER_TIMEOUT"
  | "PROVIDER_BAD_RESPONSE"
  | "PROVIDER_UNSUPPORTED_LANG"
  | "PROVIDER_NOT_CONFIGURED"
  | "PROVIDER_HOST_BLOCKED"
  | "SECRET_STORE"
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
  /** Hugging Face id of the model the engine loads. */
  model: string;
  /** Model download in progress, or a failed one until dismissed. */
  download: ModelDownload | null;
}

export interface ModelDownload {
  model: string;
  percent: number;
  error: AppError | null;
}

export type VoiceModelTier = "fastest" | "balanced" | "precise" | "qualityLight" | "quality" | "best";

/** A catalog entry plus what is on this Mac. */
export interface VoiceModel {
  id: string;
  family: string;
  params: string;
  quant: string;
  sizeBytes: number;
  tier: VoiceModelTier;
  installed: boolean;
  /** Bytes on disk, including a partial download. */
  diskBytes: number;
}

export interface VoiceModels {
  models: VoiceModel[];
  /** Disk used by the engine's Python packages. */
  packagesBytes: number;
}

export interface AppStatus {
  /** Snapshot order; older snapshots are ignored. */
  seq: number;
  blackholeFound: boolean;
  inputDevice: string | null;
  speakerWarning: boolean;
  session: SessionState;
  /** Effective mode right now. */
  mode: OutgoingMode;
  /** Mode the user selected (shown in the control). */
  chosenMode: OutgoingMode;
  muted: boolean;
  talkMode: TalkMode;
  /** Push-to-talk is pressed. */
  talking: boolean;
  myLang: Lang;
  theirLang: Lang;
  lastError: AppError | null;
  voice: VoiceSummary;
  pace: Pace;
  sessionStartedMs: number | null;
  /** A cloud provider failed and a local one is used instead. */
  providerNotice: AppError | null;
  /** Some stage would send data to a cloud provider right now. */
  cloudActive: boolean;
  privateMode: boolean;
  /** Speech-to-speech provider driving the session. */
  liveProvider: string | null;
  usage: Usage;
  subtitles: SubtitleState;
  /** Download progress (%) of the user's dictation model, while it downloads. */
  dictationDownload: number | null;
  /** Final dictation → first translated audio, in ms (FR-MET). */
  latency: { lastMs: number | null; medianMs: number | null };
}

export type SubtitleState =
  | { state: "off" }
  | { state: "starting" }
  | { state: "downloading"; percent: number }
  | { state: "waiting" }
  | { state: "listening"; apps: string[] };

export interface MeetingApp {
  id: string;
  name: string;
  bundlePrefixes: string[];
}

export const setSubtitles = (enabled: boolean, source: string) => invoke<AppStatus>("set_subtitles", { enabled, source });
export const meetingApps = () => invoke<MeetingApp[]>("meeting_apps");

export type BindError = "invalid" | "noModifier" | "duplicate" | "unavailable";
export const setHotkeys = (hotkeys: Record<string, string>) => invoke<Record<string, BindError>>("set_hotkeys", { hotkeys });

export interface Usage {
  mtChars: Record<string, number>;
  ttsChars: Record<string, number>;
  s2sSeconds: Record<string, number>;
}

export type Stage = "stt" | "mt" | "tts" | "s2s";
export type Formality = "normal" | "polite" | "veryPolite";
export type ProfileId = "offline" | "balanced" | "cloudLive" | "custom";

export interface ProviderOverrides {
  mtModel: string;
  ttsModel: string;
  ttsVoice: string;
  s2sModel: string;
  baseUrl: string;
}

export interface ProviderSettings {
  profile: ProfileId;
  outMt: string;
  outTts: string;
  outS2s: string;
  overrides: Record<string, ProviderOverrides>;
  custom: { name: string; baseUrl: string; model: string; needsKey: boolean };
  formality: Formality;
  contextUtterances: number;
  consents: Record<string, string>;
  privateMode: boolean;
}

/** One provider as shown in AI models. Never contains a key, only its mask. */
export interface ProviderView {
  id: string;
  name: string;
  cloud: boolean;
  stages: Stage[];
  needsKey: boolean;
  maskedKey: string | null;
  keyUrl: string;
  privacyUrl: string;
  defaultMtModel: string;
  defaultTtsModel: string;
  defaultTtsVoice: string;
  defaultS2sModel: string;
}

export const listProviders = () => invoke<ProviderView[]>("list_providers");
export const setProviderKey = (id: string, key: string) => invoke<ProviderView[]>("set_provider_key", { id, key });
export const deleteProviderKey = (id: string) => invoke<ProviderView[]>("delete_provider_key", { id });
export const testProvider = (id: string) => invoke<void>("test_provider", { id });
export const setPrivateMode = (on: boolean) => invoke<AppStatus>("set_private_mode", { on });
export const openProviderLink = (id: string, link: "key" | "privacy") => invoke<void>("open_provider_link", { id, link });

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

export interface Notice {
  kind: "mode" | "mute" | "cancel" | "lang" | "clickThrough" | "private" | "session" | "talk";
  value: string;
}

export const getStatus = () => invoke<AppStatus>("get_status");

export const onStatus = (cb: (s: AppStatus) => void): Promise<UnlistenFn> =>
  listen<AppStatus>("status", (e) => cb(e.payload));
export const onTranscript = (cb: (l: TranscriptLine) => void): Promise<UnlistenFn> =>
  listen<TranscriptLine>("transcript", (e) => cb(e.payload));
export const onNotice = (cb: (n: Notice) => void): Promise<UnlistenFn> =>
  listen<Notice>("notice", (e) => cb(e.payload));

export const startSession = (myLang: Lang, theirLang: Lang) =>
  invoke<AppStatus>("start_session", { cfg: { myLang, theirLang } });
export const stopSession = () => invoke<AppStatus>("stop_session");
export const setMode = (mode: OutgoingMode) => invoke<AppStatus>("set_mode", { mode });
export const setMuted = (muted: boolean) => invoke<AppStatus>("set_muted", { muted });
export const cancelPlayback = () => invoke<AppStatus>("cancel_playback");
export const toggleMyLang = () => invoke<AppStatus>("toggle_my_lang");
export const setPace = (pace: Pace) => invoke<AppStatus>("set_pace", { pace });
export type TalkMode = "auto" | "pushToTalk";
export const setTalkMode = (mode: TalkMode) => invoke<AppStatus>("set_talk_mode", { mode });
export const setTalking = (talking: boolean) => invoke<AppStatus>("set_talking", { talking });
export const quitApp = () => invoke<void>("quit_app");
export const refreshDevices = () => invoke<AppStatus>("refresh_devices");
export const requestMic = () => invoke<AppStatus>("request_mic");
export const onConfirmQuit = (cb: () => void): Promise<UnlistenFn> => listen("confirm-quit", () => cb());

export type ExportFormat = "md" | "txt" | "srt";
export const exportTranscript = (content: string, stem: string, extension: ExportFormat) =>
  invoke<string>("export_transcript", { content, stem, extension });
export const revealExport = (path: string) => invoke<void>("reveal_export", { path });

export type Folder = "data" | "logs" | "voice" | "transcripts";
export const openFolder = (folder: Folder) => invoke<void>("open_folder", { folder });
export type SettingsPane = "microphone" | "audioCapture" | "sound" | "languageRegion" | "spokenContent";
export const openSystemSettings = (pane: SettingsPane) => invoke<void>("open_system_settings", { pane });
export const getDiagnostics = () => invoke<string>("get_diagnostics");
export const setOverlayVisible = (visible: boolean) => invoke<void>("set_overlay_visible", { visible });

export const startVoiceEngine = () => invoke<AppStatus>("start_voice_engine");
export const stopVoiceEngine = () => invoke<AppStatus>("stop_voice_engine");
export const setVoiceSource = (source: VoiceSource) => invoke<AppStatus>("set_voice_source", { source });
export const startVoiceRecording = () => invoke<AppStatus>("start_voice_recording");
export const cancelVoiceRecording = () => invoke<AppStatus>("cancel_voice_recording");
export const stopVoiceRecording = (script: string) => invoke<number>("stop_voice_recording", { script });
export const testVoice = (text: string, lang: Lang) => invoke<void>("test_voice", { text, lang });
export const deleteVoice = () => invoke<AppStatus>("delete_voice");
export const playReference = () => invoke<void>("play_reference");
export const listVoiceModels = () => invoke<VoiceModels>("list_voice_models");
export const installVoiceModel = (id: string) => invoke<AppStatus>("install_voice_model", { id });
export const cancelVoiceModelInstall = () => invoke<AppStatus>("cancel_voice_model_install");
export const uninstallVoiceModel = (id: string) => invoke<AppStatus>("uninstall_voice_model", { id });
export const setVoiceModel = (id: string) => invoke<AppStatus>("set_voice_model", { id });
export const removeVoicePackages = () => invoke<AppStatus>("remove_voice_packages");

/** True when `e` is an error object sent by the backend. */
export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "code" in e && "detail" in e;
}

/** Normalise anything thrown by `invoke` into an AppError. */
export function toAppError(e: unknown): AppError {
  return isAppError(e) ? e : { code: "INTERNAL", detail: String(e) };
}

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
  voiceModel: string;
  passthroughWhenIdle: boolean;
  talkMode: TalkMode;
  /** Hear translated speech on your own output too, 0–1 (0 = off). */
  monitorVolume: number;
  uiLanguage: "auto" | "id" | "en";
  overlay: OverlaySettings;
  hotkeys: Record<string, string>;
  cloneConsentAt: string | null;
  onboardingDone: boolean;
  providers: ProviderSettings;
  subtitles: { enabled: boolean; source: string; remindedAt: string | null };
}

export const getSettings = () => invoke<Settings>("get_settings");
export const updateSettings = (settings: Settings) => invoke<Settings>("update_settings", { settings });
export const onSettings = (cb: (s: Settings) => void): Promise<UnlistenFn> =>
  listen<Settings>("settings", (e) => cb(e.payload));
