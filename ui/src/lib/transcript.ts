import type { TranscriptLine } from "./api";

/** Replace the line with the same id+direction in place, else append; keep the last `max`. */
export function applyLine(lines: TranscriptLine[], line: TranscriptLine, max = 3): TranscriptLine[] {
  const i = lines.findIndex((l) => l.id === line.id && l.direction === line.direction);
  const next = i >= 0 ? lines.map((l, j) => (j === i ? line : l)) : [...lines, line];
  return Number.isFinite(max) && next.length > max ? next.slice(next.length - max) : next;
}

export function toMarkdown(lines: TranscriptLine[]): string {
  return lines
    .map((l) => `**${l.direction === "me" ? "Saya" : "Mereka"}:** ${l.original}\n> ${l.translated}\n`)
    .join("\n");
}
