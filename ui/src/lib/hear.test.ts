import { describe, expect, it } from "vitest";
import { whatTheyHear } from "./hear";
import type { AppStatus } from "./api";

const base: AppStatus = {
  seq: 1,
  blackholeFound: true,
  inputDevice: "MacBook Pro Microphone",
  speakerWarning: false,
  session: { state: "live" },
  mode: "voice",
  chosenMode: "voice",
  muted: false,
  talkMode: "auto",
  talking: false,
  myLang: "id",
  theirLang: "ja",
  lastError: null,
  voice: { source: "system", engine: { state: "off" }, enrolled: false, recording: false, model: "m", download: null },
  pace: "live",
  sessionStartedMs: 0,
  providerNotice: null,
  cloudActive: false,
  privateMode: false,
  liveProvider: null,
  usage: { mtChars: {}, ttsChars: {}, s2sSeconds: {} },
  subtitles: { state: "off" },
  dictationDownload: null,
  latency: { lastMs: 820, medianMs: 900 },
};
const s = (patch: Partial<AppStatus>): AppStatus => ({ ...base, ...patch });

describe("whatTheyHear", () => {
  it("mute wins over everything", () => {
    expect(whatTheyHear(s({ muted: true, blackholeFound: false })).hear).toBe("muted");
  });
  it("no virtual mic means the physical mic", () => {
    expect(whatTheyHear(s({ blackholeFound: false })).chip).toBe("noVirtualMic");
  });
  it("idle depends on the passthrough setting", () => {
    expect(whatTheyHear(s({ session: { state: "idle" } })).hear).toBe("idle");
    expect(whatTheyHear(s({ session: { state: "idle" } }), false).hear).toBe("idleNoPassthrough");
  });
  it("same language passes the original voice through", () => {
    expect(whatTheyHear(s({ theirLang: "id" })).hear).toBe("sameLang");
  });
  it("voice mode tells which voice speaks", () => {
    expect(whatTheyHear(s({})).hear).toBe("voiceSystem");
    const clone = { source: "clone" as const, enrolled: true, recording: false, model: "m", download: null };
    expect(whatTheyHear(s({ voice: { ...clone, engine: { state: "ready" } } }))).toEqual({ hear: "voiceClone", chip: "clone", tone: "ai" });
    expect(whatTheyHear(s({ voice: { ...clone, engine: { state: "starting" } } })).hear).toBe("voiceCloneNotReady");
  });
  it("cloud voices are named, private mode keeps the local voice", () => {
    expect(whatTheyHear(s({ liveProvider: "Google Gemini" })).hear).toBe("voiceLive");
    const ps = { outTts: "elevenlabs", consents: { elevenlabs: "2026" } } as never;
    expect(whatTheyHear(s({}), true, ps).chip).toBe("cloudVoice");
    expect(whatTheyHear(s({ privateMode: true }), true, ps).hear).toBe("voiceSystem");
  });
  it("text and original modes keep the original voice", () => {
    expect(whatTheyHear(s({ mode: "text" })).chip).toBe("text");
    expect(whatTheyHear(s({ mode: "off" })).hear).toBe("off");
  });
});
