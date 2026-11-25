import { LANG_FLAG, MODE_LABEL, type AppStatus, type TranscriptLine } from "./lib/api";
import { useStatus } from "./lib/useStatus";
import { useTranscript } from "./lib/useTranscript";

function sessionDot(s: AppStatus["session"]): { cls: string; label: string } {
  switch (s.state) {
    case "live":
      return { cls: "dot live", label: "live" };
    case "connecting":
      return { cls: "dot warn", label: "menyambung…" };
    case "reconnecting":
      return { cls: "dot warn", label: `menyambung ulang (${s.attempt})` };
    case "failed":
      return { cls: "dot fail", label: s.reason };
    default:
      return { cls: "dot idle", label: "belum mulai" };
  }
}

export default function Overlay() {
  const [status] = useStatus();
  const [lines] = useTranscript(3);
  if (!status) return null;
  return <OverlayView status={status} lines={lines} />;
}

/**
 * The whole overlay is one drag region. "deep" makes every descendant draggable;
 * Tauri's plain form only drags when the exact clicked element carries the attribute,
 * which made the text-covered overlay impossible to move.
 */
export function OverlayView({ status, lines }: { status: AppStatus; lines: TranscriptLine[] }) {
  const dot = sessionDot(status.session);
  return (
    <div className="overlay" data-tauri-drag-region="deep">
      <div className="overlay-lines">
        {lines.length === 0 && (
          <div className="overlay-empty">
            {status.session.state === "live" ? "Silakan bicara…" : "Easy Meeting siap"}
          </div>
        )}
        {lines.map((l) => (
          <div key={`${l.direction}-${l.id}`} className={`line ${l.isFinal ? "" : "partial"}`}>
            <span className="who">
              {l.direction === "me" ? `${LANG_FLAG[status.myLang]} Saya` : `${LANG_FLAG[status.theirLang]} Mereka`}
            </span>
            <span className="text">
              <span className="original">{l.original}</span>
              <span className="translated">{l.translated}</span>
            </span>
          </div>
        ))}
      </div>
      <div className="overlay-footer">
        <span className={dot.cls} />
        <span>{dot.label}</span>
        <span className="sep">·</span>
        <span>
          {status.myLang}→{status.theirLang}
        </span>
        <span className="sep">·</span>
        <span>{MODE_LABEL[status.mode]}</span>
        {status.voice.source === "clone" && status.voice.engine.state === "ready" && <span>· 🎙 suara saya</span>}
        {status.muted && <span className="badge">Bisu</span>}
      </div>
    </div>
  );
}
