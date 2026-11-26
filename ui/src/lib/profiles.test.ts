import { describe, expect, it } from "vitest";
import { applyProfile, missingConsents, missingKeys } from "./profiles";
import type { ProviderSettings, ProviderView } from "./api";

const ps: ProviderSettings = {
  profile: "offline",
  outMt: "apple",
  outTts: "local",
  outS2s: "",
  overrides: {},
  custom: { name: "", baseUrl: "", model: "", needsKey: false },
  formality: "polite",
  contextUtterances: 3,
  consents: {},
  privateMode: false,
};
const pv = (id: string, cloud: boolean, needsKey: boolean, maskedKey: string | null = null): ProviderView => ({
  id,
  name: id,
  cloud,
  stages: ["mt"],
  needsKey,
  maskedKey,
  keyUrl: "",
  privacyUrl: "",
  defaultMtModel: "",
  defaultTtsModel: "",
  defaultTtsVoice: "",
  defaultS2sModel: "",
});

describe("profiles", () => {
  it("offline resets every stage to local", () => {
    expect(applyProfile({ ...ps, outMt: "gemini", outS2s: "gemini" }, "offline", [])).toMatchObject({ outMt: "apple", outTts: "local", outS2s: "" });
  });

  it("balanced picks the first translator that is ready", () => {
    const providers = [pv("gemini", true, true), pv("openai", true, true, "··· abcd"), pv("ollama", false, false)];
    expect(applyProfile(ps, "balanced", providers).outMt).toBe("openai");
    expect(applyProfile(ps, "balanced", [pv("gemini", true, true)]).outMt).toBe("gemini");
  });

  it("cloud simultaneous uses speech-to-speech", () => {
    expect(applyProfile(ps, "cloudLive", []).outS2s).toBe("gemini");
  });

  it("reports missing consents and keys for cloud stages only", () => {
    const providers = [pv("gemini", true, true), pv("ollama", false, false)];
    const s = { ...ps, outMt: "ollama", outS2s: "gemini" };
    expect(missingConsents(s, providers)).toEqual(["gemini"]);
    expect(missingConsents({ ...s, consents: { gemini: "2026" } }, providers)).toEqual([]);
    expect(missingKeys(s, providers)).toEqual(["gemini"]);
  });
});
