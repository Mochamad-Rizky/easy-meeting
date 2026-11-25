import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { OverlayView } from "./Overlay";
import type { AppStatus, TranscriptLine } from "./lib/api";

const status: AppStatus = {
  hasApiKey: true,
  apiKeyMasked: "FAKEKE…xyz",
  blackholeFound: true,
  inputDevice: "Mic",
  speakerWarning: false,
  session: { state: "live" },
  mode: "voice",
  muted: false,
  myLang: "id",
  theirLang: "ja",
  lastError: null,
  voice: { source: "clone", engine: { state: "ready" }, enrolled: true, recording: false },
};
const line: TranscriptLine = { id: 1, direction: "me", original: "halo", translated: "こんにちは", isFinal: true };

describe("OverlayView", () => {
  it("whole overlay is a deep drag region so text can be grabbed", () => {
    const html = renderToStaticMarkup(<OverlayView status={status} lines={[line]} />);
    expect(html).toMatch(/^<div class="overlay"[^>]*data-tauri-drag-region="deep"/);
    // children must not opt out or use the exact-target-only form
    expect(html).not.toContain('data-tauri-drag-region=""');
    expect(html).not.toContain('data-tauri-drag-region="false"');
    expect(html).toContain("こんにちは");
    expect(html).toContain("suara saya");
  });
});
