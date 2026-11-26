import { describe, expect, it } from "vitest";
import { newer } from "./useStatus";
import type { AppStatus } from "./api";

const s = (seq: number, state: "connecting" | "live") => ({ seq, session: { state } }) as unknown as AppStatus;

describe("newer", () => {
  it("a late reply never overwrites a newer status event", () => {
    const live = s(8, "live");
    expect(newer(live, s(7, "connecting"))).toBe(live);
    expect(newer(s(7, "connecting"), live)).toBe(live);
    expect(newer(null, live)).toBe(live);
  });
});
