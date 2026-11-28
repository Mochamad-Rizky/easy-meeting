import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => new Promise(() => {})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

import ModelsScreen from "./ModelsScreen";
import { I18nProvider } from "../i18n";
import type { ScreenProps } from "./types";

const props = (privateMode: boolean, cloudActive: boolean): ScreenProps =>
  ({
    status: {
      voice: { source: "system", engine: { state: "off" }, enrolled: false, recording: false, model: "m", download: null },
      usage: { mtChars: { gemini: 1234 }, ttsChars: {}, s2sSeconds: {} },
      providerNotice: null,
      cloudActive,
      privateMode,
    },
    settings: {
      providers: {
        profile: "offline",
        outMt: "apple",
        outTts: "local",
        outS2s: "",
        overrides: {},
        custom: { name: "", baseUrl: "", model: "", needsKey: false },
        formality: "polite",
        contextUtterances: 3,
        consents: {},
        privateMode,
      },
    },
    run: (f: () => Promise<unknown>) => f(),
  }) as unknown as ScreenProps;

const render = (p: ScreenProps) =>
  renderToStaticMarkup(
    <I18nProvider locale="id">
      <ModelsScreen {...p} />
    </I18nProvider>,
  );

describe("ModelsScreen", () => {
  it("shows the four profiles with privacy and cost facts", () => {
    const html = render(props(false, false));
    for (const name of ["Offline", "Seimbang", "Cloud simultan", "Kustom"]) expect(html).toContain(name);
    expect(html).toContain('aria-checked="true"');
    expect(html).toContain("Privasi: Lokal");
    expect(html).toContain("Biaya: Gratis");
  });

  it("stages are read-only outside the Custom profile", () => {
    const html = render(props(false, false));
    expect(html).toContain("Pilih profil Kustom");
    expect(html.match(/<select[^>]*disabled=""/g)?.length).toBe(3);
  });

  it("private mode is announced and cloud usage is listed", () => {
    const html = render(props(true, false));
    expect(html).toContain("Mode privat aktif");
    expect(html).toContain("1.234 karakter");
  });

  it("never renders emoji", () => {
    expect(render(props(false, true))).not.toMatch(/\p{Extended_Pictographic}/u);
  });
});
