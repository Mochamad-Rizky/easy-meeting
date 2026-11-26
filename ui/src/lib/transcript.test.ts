import { describe, expect, it } from "vitest";
import { applyLine, toMarkdown } from "./transcript";
import type { TranscriptLine } from "./api";

const line = (id: number, original: string, done = false): TranscriptLine => ({
  id,
  direction: "me",
  original,
  translated: original.toUpperCase(),
  status: done ? "done" : "partial",
  atMs: 0,
});

describe("applyLine", () => {
  it("updates_in_place", () => {
    const out = applyLine([line(1, "a")], line(1, "ab"));
    expect(out).toEqual([line(1, "ab")]);
  });
  it("appends_new", () => {
    const out = applyLine([line(1, "a", true)], line(2, "b"));
    expect(out.map((l) => l.id)).toEqual([1, 2]);
  });
  it("keeps_last_three", () => {
    let lines: TranscriptLine[] = [];
    for (const id of [1, 2, 3, 4]) lines = applyLine(lines, line(id, "x"));
    expect(lines.map((l) => l.id)).toEqual([2, 3, 4]);
  });
  it("keeps_all_when_max_is_infinite", () => {
    let lines: TranscriptLine[] = [];
    for (const id of [1, 2, 3, 4]) lines = applyLine(lines, line(id, "x"), Infinity);
    expect(lines).toHaveLength(4);
  });
});

describe("toMarkdown", () => {
  it("formats_speaker_and_translation", () => {
    expect(toMarkdown([line(1, "halo")])).toBe("**Saya:** halo\n> HALO\n");
  });
});
