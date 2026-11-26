import type { TranscriptLine } from "./api";
import { formatClock } from "./format";

/** Replace the line with the same id+direction in place, else append; keep the last `max`. */
export function applyLine(lines: TranscriptLine[], line: TranscriptLine, max = 3): TranscriptLine[] {
  const i = lines.findIndex((l) => l.id === line.id && l.direction === line.direction);
  const next = i >= 0 ? lines.map((l, j) => (j === i ? line : l)) : [...lines, line];
  return Number.isFinite(max) && next.length > max ? next.slice(next.length - max) : next;
}

export interface ExportLabels {
  me: string;
  them: string;
  cancelled: string;
  failed: string;
}

/** Lines worth exporting: finished utterances only, oldest first. */
function finished(lines: TranscriptLine[]): TranscriptLine[] {
  return lines.filter((l) => l.status !== "partial" && l.status !== "translating").sort((a, b) => a.atMs - b.atMs);
}

function who(l: TranscriptLine, labels: ExportLabels) {
  return l.direction === "me" ? labels.me : labels.them;
}

function translationText(l: TranscriptLine, labels: ExportLabels) {
  if (l.status === "failed") return `(${labels.failed})`;
  return l.status === "cancelled" ? `${l.translated} (${labels.cancelled})` : l.translated;
}

export function toMarkdown(lines: TranscriptLine[], labels: ExportLabels): string {
  const ls = finished(lines);
  const t0 = ls[0]?.atMs ?? 0;
  return ls
    .map((l) => `**${who(l, labels)}** · ${formatClock(l.atMs - t0)}\n\n${l.original}\n\n> ${translationText(l, labels)}\n`)
    .join("\n");
}

export function toPlainText(lines: TranscriptLine[], labels: ExportLabels): string {
  const ls = finished(lines);
  const t0 = ls[0]?.atMs ?? 0;
  return ls.map((l) => `[${formatClock(l.atMs - t0)}] ${who(l, labels)}: ${l.original}\n    ${translationText(l, labels)}\n`).join("\n");
}

function srtTime(ms: number): string {
  const p = (n: number, w = 2) => String(n).padStart(w, "0");
  const t = Math.max(0, Math.round(ms));
  return `${p(Math.floor(t / 3_600_000))}:${p(Math.floor((t % 3_600_000) / 60_000))}:${p(Math.floor((t % 60_000) / 1000))},${p(t % 1000, 3)}`;
}

/** SubRip subtitles of the translations; each cue lasts until the next (max 6 s, min 1 s). */
export function toSrt(lines: TranscriptLine[], labels: ExportLabels): string {
  const ls = finished(lines).filter((l) => l.status !== "failed");
  const t0 = ls[0]?.atMs ?? 0;
  return ls
    .map((l, i) => {
      const start = l.atMs - t0;
      const next = ls[i + 1] ? ls[i + 1].atMs - t0 : start + 4000;
      const end = Math.max(start + 1000, Math.min(next, start + 6000));
      return `${i + 1}\n${srtTime(start)} --> ${srtTime(end)}\n${who(l, labels)}: ${l.translated}\n`;
    })
    .join("\n");
}
