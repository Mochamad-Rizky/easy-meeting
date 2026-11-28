import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { OverlayView } from "./Overlay";
import { I18nProvider } from "../i18n";
import type { AppStatus, Settings, TranscriptLine } from "../lib/api";

const status: AppStatus = {
  seq: 1,
  blackholeFound: true,
  inputDevice: "Mic",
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
  voice: { source: "clone", engine: { state: "ready" }, enrolled: true, recording: false, model: "m", download: null },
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
const settings = {
  uiLanguage: "id",
  passthroughWhenIdle: true,
  overlay: { textSize: "l", opacity: 0.6, lines: 2, showOriginal: true, showLatency: false, hideFromScreenShare: true, clickThrough: false, showOnSessionStart: true },
} as Settings;
const line = (p: Partial<TranscriptLine>): TranscriptLine => ({ id: 1, direction: "me", original: "halo", translated: "こんにちは", status: "done", atMs: 0, ...p });

const render = (s: AppStatus, lines: TranscriptLine[], opts: Partial<Settings["overlay"]> = {}) =>
  renderToStaticMarkup(
    <I18nProvider locale="id">
      <OverlayView status={s} settings={{ ...settings, overlay: { ...settings.overlay, ...opts } }} lines={lines} notice={null} />
    </I18nProvider>,
  );

describe("OverlayView", () => {
  it("whole overlay is a deep drag region so text can be grabbed", () => {
    const html = render(status, [line({})]);
    expect(html).toMatch(/^<div class="ov size-l" data-tauri-drag-region="deep"/);
    expect(html).not.toContain('data-tauri-drag-region=""');
    expect(html).not.toContain('data-tauri-drag-region="false"');
  });

  it("always says what participants hear, without emoji or flags", () => {
    const html = render(status, [line({})]);
    expect(html).toContain("SUARA AI (SAYA)");
    expect(html).toContain("ID→JA");
    expect(html).not.toMatch(/\p{Extended_Pictographic}|\p{Regional_Indicator}/u);
  });

  it("shows translation big and original small, original can be hidden", () => {
    expect(render(status, [line({})])).toMatch(/ov-sub"><bdi>halo<\/bdi>.*ov-main">こんにちは/);
    expect(render(status, [line({})], { showOriginal: false })).not.toContain("<bdi>halo</bdi>");
  });

  it("renders partial, pending and muted states", () => {
    expect(render(status, [line({ status: "partial", translated: "" })])).toContain('ov-line partial');
    expect(render(status, [line({ status: "translating", translated: "" })])).toContain("ov-pending");
    expect(render({ ...status, muted: true }, [])).toContain("BISU");
  });

  it("push to talk shows a talk button during a session", () => {
    expect(render({ ...status, talkMode: "pushToTalk" }, [])).toContain("Klik untuk bicara");
    expect(render({ ...status, talkMode: "pushToTalk", talking: true }, [])).toMatch(/ov-talk on[^>]*>Selesai</);
    expect(render(status, [])).not.toContain("ov-talk");
  });

  it("shows latency only when enabled", () => {
    expect(render(status, [line({})], { showLatency: true })).toContain("0,8 dtk");
    expect(render(status, [line({})])).not.toContain("0,8 dtk");
  });

  it("empty overlay invites the user to speak during a session", () => {
    expect(render(status, [])).toContain("Silakan bicara");
    expect(render({ ...status, session: { state: "idle" } }, [])).toContain("Easy Meeting siap");
  });
});
