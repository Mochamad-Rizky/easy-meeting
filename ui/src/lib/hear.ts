import type { AppStatus } from "./api";

export type HearKey =
  | "voiceClone"
  | "voiceSystem"
  | "voiceCloneNotReady"
  | "text"
  | "off"
  | "muted"
  | "sameLang"
  | "noVirtualMic"
  | "idle"
  | "idleNoPassthrough";

export type ChipKey = "clone" | "system" | "text" | "off" | "muted" | "noVirtualMic";
export type ChipTone = "ai" | "neutral" | "danger" | "warn";

/** What participants hear right now (UI spec principle 2, §9.3 and §6.4). */
export function whatTheyHear(s: AppStatus, passthroughWhenIdle = true): { hear: HearKey; chip: ChipKey; tone: ChipTone } {
  const live = s.session.state === "live" || s.session.state === "connecting";
  if (s.muted) return { hear: "muted", chip: "muted", tone: "danger" };
  if (!s.blackholeFound) return { hear: "noVirtualMic", chip: "noVirtualMic", tone: "warn" };
  if (!live) return { hear: passthroughWhenIdle ? "idle" : "idleNoPassthrough", chip: "off", tone: "neutral" };
  if (s.myLang === s.theirLang) return { hear: "sameLang", chip: "off", tone: "neutral" };
  if (s.mode === "off") return { hear: "off", chip: "off", tone: "neutral" };
  if (s.mode === "text") return { hear: "text", chip: "text", tone: "neutral" };
  if (s.voice.source === "clone") {
    return s.voice.engine.state === "ready"
      ? { hear: "voiceClone", chip: "clone", tone: "ai" }
      : { hear: "voiceCloneNotReady", chip: "system", tone: "ai" };
  }
  return { hear: "voiceSystem", chip: "system", tone: "ai" };
}
