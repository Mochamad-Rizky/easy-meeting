import type { AppError, AppStatus, Settings, TranscriptLine } from "../lib/api";
import type { ToastState } from "../components/ui";

export type ScreenId = "session" | "transcript" | "voice" | "models" | "devices" | "settings" | "about";

/** What every screen receives from the app shell. */
export interface ScreenProps {
  status: AppStatus;
  setStatus: (s: AppStatus) => void;
  settings: Settings;
  updateSettings: (patch: (s: Settings) => Settings) => Promise<void>;
  lines: TranscriptLine[];
  clearLines: () => void;
  navigate: (s: ScreenId) => void;
  /** Run a backend call, surfacing any error as a banner. */
  run: <T>(f: () => Promise<T>) => Promise<T | undefined>;
  showError: (e: AppError | null) => void;
  toast: (t: ToastState) => void;
}

export const LANGS = ["id", "en", "ja"] as const;
