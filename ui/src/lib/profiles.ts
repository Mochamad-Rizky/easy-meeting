import type { ProfileId, ProviderSettings, ProviderView } from "./api";

/** Providers that can run without more setup (key saved or not needed). */
export function usable(p: ProviderView | undefined): boolean {
  return !!p && (!p.needsKey || p.maskedKey !== null);
}

const BALANCED_MT = ["deepl", "gemini", "openai", "custom", "ollama"];

/** Stage choices for a profile preset (UI spec §5.4a). "custom" keeps the current choice. */
export function applyProfile(ps: ProviderSettings, profile: ProfileId, providers: ProviderView[]): ProviderSettings {
  const by = (id: string) => providers.find((p) => p.id === id);
  switch (profile) {
    case "offline":
      return { ...ps, profile, outMt: "apple", outTts: "local", outS2s: "" };
    case "balanced": {
      const mt = BALANCED_MT.find((id) => usable(by(id))) ?? "gemini";
      return { ...ps, profile, outMt: mt, outTts: "local", outS2s: "" };
    }
    case "cloudLive":
      return { ...ps, profile, outS2s: "gemini" };
    case "custom":
      return { ...ps, profile };
  }
}

/** Cloud providers the chosen stages would use but the user has not agreed to yet. */
export function missingConsents(ps: ProviderSettings, providers: ProviderView[]): string[] {
  const ids = [ps.outMt, ps.outTts, ps.outS2s].filter((id) => id && id !== "apple" && id !== "local");
  return [...new Set(ids)].filter((id) => providers.find((p) => p.id === id)?.cloud && !ps.consents[id]);
}

/** Providers a profile needs that have no key yet. */
export function missingKeys(ps: ProviderSettings, providers: ProviderView[]): string[] {
  const ids = [ps.outMt, ps.outTts, ps.outS2s].filter((id) => id && id !== "apple" && id !== "local");
  return [...new Set(ids)].filter((id) => !usable(providers.find((p) => p.id === id)));
}
