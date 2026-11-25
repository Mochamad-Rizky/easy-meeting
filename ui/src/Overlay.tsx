import { LANG_FLAG, MODE_LABEL, type AppStatus } from "./lib/api";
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
  const dot = sessionDot(status.session);

  return (
    <div className="overlay" data-tauri-drag-region>
      <div className="overlay-lines" data-tauri-drag-region>
        {lines.length === 0 && (
          <div className="overlay-empty" data-tauri-drag-region>
            {status.session.state === "live" ? "Silakan bicara…" : "Easy Meeting siap"}
          </div>
        )}
        {lines.map((l) => (
          <div key={`${l.direction}-${l.id}`} className={`line ${l.isFinal ? "" : "partial"}`} data-tauri-drag-region>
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
      <div className="overlay-footer" data-tauri-drag-region>
        <span className={dot.cls} />
        <span>{dot.label}</span>
        <span className="sep">·</span>
        <span>
          {status.myLang}→{status.theirLang}
        </span>
        <span className="sep">·</span>
        <span>{MODE_LABEL[status.mode]}</span>
        {status.muted && <span className="badge">Bisu</span>}
      </div>
    </div>
  );
}
