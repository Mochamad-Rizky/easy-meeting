import { describe, expect, it } from "vitest";
import { ENROLL_SCRIPTS, formatSeconds } from "./voice";

describe("ENROLL_SCRIPTS", () => {
  it("has an English and an Indonesian script of readable length", () => {
    expect(Object.keys(ENROLL_SCRIPTS).sort()).toEqual(["en", "id"]);
    for (const s of Object.values(ENROLL_SCRIPTS)) {
      const words = s.text.trim().split(/\s+/).length;
      expect(words).toBeGreaterThanOrEqual(20); // ≥ ~8 s of speech
      expect(words).toBeLessThanOrEqual(50); // ≤ ~25 s, under the 30 s limit
    }
  });
});

describe("formatSeconds", () => {
  it("formats m:ss", () => {
    expect(formatSeconds(9)).toBe("0:09");
    expect(formatSeconds(65)).toBe("1:05");
    expect(formatSeconds(12.7)).toBe("0:12");
  });
});
