import { describe, expect, it } from "vitest";
import { ENROLL_SCRIPTS } from "./voice";

describe("ENROLL_SCRIPTS", () => {
  it("has an English and an Indonesian script of readable length", () => {
    expect(Object.keys(ENROLL_SCRIPTS).sort()).toEqual(["en", "id"]);
    for (const text of Object.values(ENROLL_SCRIPTS)) {
      const words = text.trim().split(/\s+/).length;
      expect(words).toBeGreaterThanOrEqual(20);
      expect(words).toBeLessThanOrEqual(50);
    }
  });
});
