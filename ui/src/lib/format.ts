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

/** Disk size: "1,7 GB" / "1.7 GB" from 1 GB on, whole MB below. */
export function formatBytes(n: number, locale: Locale): string {
  if (n >= 1e9) return `${formatDecimal(n / 1e9, locale)} GB`;
  return `${Math.max(0, Math.round(n / 1e6)).toLocaleString(locale === "id" ? "id-ID" : "en-US")} MB`;
}

/** File name stem for exports: easy-meeting-YYYY-MM-DD-HHmm (local time). */
export function exportStem(d: Date): string {
  return `easy-meeting-${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}-${pad(d.getHours())}${pad(d.getMinutes())}`;
}

/** Keyboard event → accelerator string the backend understands, or null while only modifiers are held. */
export function acceleratorFromEvent(e: { ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; code: string }): string | null {
  const key = /^Key[A-Z]$/.test(e.code)
    ? e.code.slice(3)
    : /^Digit\d$/.test(e.code)
      ? e.code.slice(5)
      : /^F\d{1,2}$/.test(e.code) || ["Space", "Comma", "Period", "Slash", "Semicolon", "Quote", "BracketLeft", "BracketRight", "Minus", "Equal", "Backquote"].includes(e.code)
        ? e.code
        : null;
  if (!key) return null;
  const mods = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Command"].filter(Boolean);
  return [...mods, key].join("+");
}

/** "Control+Alt+M" → "⌃⌥M" (macOS key symbols, UI spec §3.7). */
export function formatAccelerator(acc: string): string {
  const sym: Record<string, string> = { Control: "⌃", Ctrl: "⌃", Alt: "⌥", Option: "⌥", Shift: "⇧", Command: "⌘", Cmd: "⌘", Super: "⌘" };
  return acc
    .split("+")
    .map((p) => sym[p] ?? (p.startsWith("Key") ? p.slice(3) : p.startsWith("Digit") ? p.slice(5) : p))
    .join("");
}
