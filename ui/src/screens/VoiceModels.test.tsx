import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => new Promise(() => {})) }));

import VoiceModels, { modelName } from "./VoiceModels";
import { I18nProvider } from "../i18n";
import type { ScreenProps } from "./types";

const status = (error: boolean) =>
  ({
    voice: {
      source: "clone",
      engine: { state: "off" },
      enrolled: false,
      recording: false,
      model: "mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit",
      download: error ? { model: "x", percent: 0, error: { code: "VOICE_MODEL_DOWNLOAD", detail: "offline" } } : null,
    },
  }) as unknown as ScreenProps["status"];

const render = (error: boolean) =>
  renderToStaticMarkup(
    <I18nProvider locale="en">
      <VoiceModels status={status(error)} setStatus={() => {}} run={(f) => f()} />
    </I18nProvider>,
  );

describe("VoiceModels", () => {
  it("names a model by family, size and precision", () => {
    expect(modelName({ family: "Qwen3-TTS", params: "1.7B", quant: "8-bit" })).toBe("Qwen3-TTS 1.7B · 8-bit");
  });

  it("shows the catalog section and the packages row", () => {
    const html = render(false);
    expect(html).toContain("Voice models");
    expect(html).toContain("Voice engine Python packages");
    expect(html).not.toContain("could not be downloaded");
  });

  it("shows a failed download", () => {
    expect(render(true)).toContain("could not be downloaded");
  });
});
