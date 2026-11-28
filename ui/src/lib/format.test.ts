import { describe, expect, it } from "vitest";
import { acceleratorFromEvent, exportStem, formatAccelerator, formatBytes, formatClock, formatDecimal } from "./format";

describe("format", () => {
  it("clock", () => {
    expect(formatClock(9_400)).toBe("0:09");
    expect(formatClock(65_000)).toBe("1:05");
    expect(formatClock(3_725_000)).toBe("1:02:05");
  });
  it("decimal follows locale", () => {
    expect(formatDecimal(0.83, "id")).toBe("0,8");
    expect(formatDecimal(0.83, "en")).toBe("0.8");
  });
  it("bytes as GB or MB", () => {
    expect(formatBytes(1_711_328_624, "id")).toBe("1,7 GB");
    expect(formatBytes(1_711_328_624, "en")).toBe("1.7 GB");
    expect(formatBytes(506_000_000, "en")).toBe("506 MB");
  });
  it("export stem is local date and time", () => {
    expect(exportStem(new Date(2026, 10, 26, 14, 2))).toBe("easy-meeting-2026-11-26-1402");
  });
  it("builds accelerators from key events", () => {
    const ev = (code: string, mods: Partial<{ ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean }> = {}) => ({
      ctrlKey: false,
      altKey: false,
      shiftKey: false,
      metaKey: false,
      code,
      ...mods,
    });
    expect(acceleratorFromEvent(ev("KeyM", { ctrlKey: true, altKey: true }))).toBe("Control+Alt+M");
    expect(acceleratorFromEvent(ev("Digit3", { metaKey: true, shiftKey: true }))).toBe("Shift+Command+3");
    expect(acceleratorFromEvent(ev("AltLeft", { altKey: true }))).toBeNull();
  });
  it("accelerators use mac symbols", () => {
    expect(formatAccelerator("Control+Alt+M")).toBe("⌃⌥M");
    expect(formatAccelerator("Control+Alt+Digit1")).toBe("⌃⌥1");
  });
});
