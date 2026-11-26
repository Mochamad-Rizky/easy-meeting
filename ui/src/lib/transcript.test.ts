import { describe, expect, it } from "vitest";
import { applyLine, toMarkdown, toPlainText, toSrt } from "./transcript";
import type { LineStatus, TranscriptLine } from "./api";

const line = (id: number, original: string, status: LineStatus = "partial", atMs = 0, direction: "me" | "them" = "me"): TranscriptLine => ({
  id,
  direction,
  original,
  translated: original.toUpperCase(),
  status,
  atMs,
});
const labels = { me: "Saya", them: "Mereka", cancelled: "dibatalkan", failed: "gagal" };

describe("applyLine", () => {
  it("updates_in_place", () => {
    expect(applyLine([line(1, "a")], line(1, "ab"))).toEqual([line(1, "ab")]);
  });
  it("appends_new", () => {
    expect(applyLine([line(1, "a", "done")], line(2, "b")).map((l) => l.id)).toEqual([1, 2]);
  });
  it("keeps_last_three", () => {
    let lines: TranscriptLine[] = [];
    for (const id of [1, 2, 3, 4]) lines = applyLine(lines, line(id, "x"));
    expect(lines.map((l) => l.id)).toEqual([2, 3, 4]);
  });
  it("same id in the other direction is a different line", () => {
    expect(applyLine([line(1, "a")], line(1, "b", "partial", 0, "them"))).toHaveLength(2);
  });
});

describe("exports", () => {
  const lines = [
    line(1, "halo", "done", 10_000),
    line(2, "hai", "done", 12_500, "them"),
    line(3, "lagi", "partial", 14_000),
    line(4, "batal", "cancelled", 20_000),
  ];

  it("markdown skips unfinished lines and uses relative time", () => {
    const md = toMarkdown(lines, labels);
    expect(md).toContain("**Saya** · 0:00\n\nhalo\n\n> HALO");
    expect(md).toContain("**Mereka** · 0:02");
    expect(md).not.toContain("lagi");
    expect(md).toContain("BATAL (dibatalkan)");
  });

  it("plain text has one block per utterance", () => {
    expect(toPlainText(lines, labels).split("\n\n")).toHaveLength(3);
  });

  it("srt cues are numbered with comma milliseconds and bounded durations", () => {
    const srt = toSrt(lines, labels);
    expect(srt.startsWith("1\n00:00:00,000 --> 00:00:02,500\nSaya: HALO\n")).toBe(true);
    expect(srt).toContain("2\n00:00:02,500 --> 00:00:08,500\nMereka: HAI");
    expect(srt).toContain("3\n00:00:10,000 --> 00:00:14,000\n");
  });
});
