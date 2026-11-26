import type { Locale } from "../i18n";

const pad = (n: number) => String(n).padStart(2, "0");

/** Elapsed time as m:ss, or h:mm:ss from one hour on. */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

/** One decimal, with the locale's decimal separator ("0,8" / "0.8"). */
export function formatDecimal(n: number, locale: Locale): string {
  return n.toLocaleString(locale === "id" ? "id-ID" : "en-US", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

/** File name stem for exports: easy-meeting-YYYY-MM-DD-HHmm (local time). */
export function exportStem(d: Date): string {
  return `easy-meeting-${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}-${pad(d.getHours())}${pad(d.getMinutes())}`;
}

/** "Control+Alt+M" → "⌃⌥M" (macOS key symbols, UI spec §3.7). */
export function formatAccelerator(acc: string): string {
  const sym: Record<string, string> = { Control: "⌃", Ctrl: "⌃", Alt: "⌥", Option: "⌥", Shift: "⇧", Command: "⌘", Cmd: "⌘", Super: "⌘" };
  return acc
    .split("+")
    .map((p) => sym[p] ?? (p.startsWith("Key") ? p.slice(3) : p.startsWith("Digit") ? p.slice(5) : p))
    .join("");
}
