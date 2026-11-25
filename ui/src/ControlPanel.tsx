import { useEffect, useRef, useState } from "react";
import {
  cancelPlayback,
  clearApiKey,
  exportTranscript,
  LANG_FLAG,
  LANG_LABEL,
  MODE_LABEL,
  setApiKey,
  setMode,
  setMuted,
  startSession,
  stopSession,
  type Lang,
  type OutgoingMode,
} from "./lib/api";
import { toMarkdown } from "./lib/transcript";
import { useStatus } from "./lib/useStatus";
import VoiceCard from "./VoiceCard";
import { useTranscript } from "./lib/useTranscript";

const MY_LANGS: Lang[] = ["id", "en"];
const THEIR_LANGS: Lang[] = ["ja", "en", "id"];
const MODES: OutgoingMode[] = ["off", "text", "voice"];
const SHORTCUTS: [string, string][] = [
  ["⌃⌥1 / 2 / 3", "Mode Mati / Teks / Suara"],
  ["⌃⌥M", "Bisu (tidak ada yang dikirim)"],
  ["⌃⌥X", "Batalkan suara terjemahan"],
  ["⌃⌥L", "Ganti bahasa saya (Indonesia ↔ Inggris)"],
];

export default function ControlPanel() {
  const [status, setStatus] = useStatus();
  const [lines, clearLines] = useTranscript(Infinity);
  const [keyInput, setKeyInput] = useState("");
  const [myLang, setMyLang] = useState<Lang>("id");
  const [theirLang, setTheirLang] = useState<Lang>("ja");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const logRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (status && status.session.state === "idle") {
      setMyLang(status.myLang);
      setTheirLang(status.theirLang);
    }
    // only sync once the first status arrives
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [status === null]);

  useEffect(() => {
    logRef.current?.scrollTo({ top: logRef.current.scrollHeight });
  }, [lines]);

  if (!status) return <main className="panel">Memuat…</main>;

  const running = status.session.state !== "idle";
  const run = async <T,>(f: () => Promise<T>): Promise<T | undefined> => {
    setBusy(true);
    setError(null);
    try {
      return await f();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="panel">
      <header className="panel-head">
        <h1>Easy Meeting</h1>
        <SessionPill status={status.session} />
      </header>

      {(error || status.lastError) && <p className="error">{error ?? status.lastError}</p>}

      <section className="card">
        <h2>Sesi</h2>
        <div className="row">
          <label>
            Bahasa saya
            <select value={myLang} disabled={running} onChange={(e) => setMyLang(e.target.value as Lang)}>
              {MY_LANGS.map((l) => (
                <option key={l} value={l}>
                  {LANG_FLAG[l]} {LANG_LABEL[l]}
                </option>
              ))}
            </select>
          </label>
          <span className="arrow">→</span>
          <label>
            Bahasa mereka
            <select value={theirLang} disabled={running} onChange={(e) => setTheirLang(e.target.value as Lang)}>
              {THEIR_LANGS.map((l) => (
                <option key={l} value={l}>
                  {LANG_FLAG[l]} {LANG_LABEL[l]}
                </option>
              ))}
            </select>
          </label>
          <span className="spacer" />
          {running ? (
            <button disabled={busy} onClick={() => run(stopSession).then((s) => s && setStatus(s))}>
              Berhenti
            </button>
          ) : (
            <button
              className="primary"
              disabled={busy || !status.hasApiKey}
              onClick={() => run(() => startSession(myLang, theirLang)).then((s) => s && setStatus(s))}
            >
              Mulai
            </button>
          )}
        </div>
        {running && status.myLang !== myLang && (
          <p className="hint">Bahasa saya sekarang: {LANG_LABEL[status.myLang]} (diganti lewat hotkey)</p>
        )}
      </section>

      <section className="card">
        <h2>Yang dikirim ke meeting</h2>
        <div className="row">
          <div className="segmented" role="radiogroup">
            {MODES.map((m) => (
              <button
                key={m}
                role="radio"
                aria-checked={status.mode === m}
                className={status.mode === m ? "on" : ""}
                disabled={!status.blackholeFound && m !== "text"}
                onClick={() => run(() => setMode(m)).then((s) => s && setStatus(s))}
              >
                {MODE_LABEL[m]}
              </button>
            ))}
          </div>
          <button
            className={status.muted ? "danger" : ""}
            onClick={() => run(() => setMuted(!status.muted)).then((s) => s && setStatus(s))}
          >
            {status.muted ? "Bisu aktif" : "Bisukan"}
          </button>
          <button onClick={() => run(cancelPlayback)}>Batalkan suara</button>
        </div>
        <p className="hint">
          {status.mode === "voice" && "Mereka hanya mendengar terjemahan dengan suara AI; suara asli Anda tidak dikirim."}
          {status.mode === "text" && "Suara asli Anda tetap terdengar; terjemahan hanya tampil di layar."}
          {status.mode === "off" && "Suara asli Anda diteruskan tanpa terjemahan."}
        </p>
      </section>

      <VoiceCard status={status} setStatus={setStatus} onError={setError} />

      <section className="card">
        <h2>Perangkat</h2>
        <ul className="checks">
          <li className={status.blackholeFound ? "ok" : "bad"}>
            {status.blackholeFound ? (
              <>BlackHole 2ch terpasang — pilih “BlackHole 2ch” sebagai mikrofon di Zoom/Meet/Teams.</>
            ) : (
              <>
                BlackHole belum terpasang — jalankan <code>brew install blackhole-2ch</code>. Sampai itu, hanya mode Teks.
              </>
            )}
          </li>
          <li className={status.inputDevice ? "ok" : "bad"}>Mikrofon: {status.inputDevice ?? "tidak ditemukan"}</li>
          {status.speakerWarning && (
            <li className="warn">Pakai headphone supaya suara mereka tidak ikut diterjemahkan.</li>
          )}
        </ul>
      </section>

      <section className="card">
        <h2>Transkrip</h2>
        <div className="log" ref={logRef}>
          {lines.length === 0 && <p className="hint">Belum ada percakapan.</p>}
          {lines.map((l) => (
            <div key={`${l.direction}-${l.id}`} className={`log-line ${l.isFinal ? "" : "partial"}`}>
              <strong>{l.direction === "me" ? "Saya" : "Mereka"}:</strong> {l.original}
              <div className="log-tr">{l.translated}</div>
            </div>
          ))}
        </div>
        <div className="row">
          <button
            disabled={lines.length === 0}
            onClick={() =>
              run(() => exportTranscript(toMarkdown(lines))).then((p) => p && setNotice(`Tersimpan: ${p}`))
            }
          >
            Export .md
          </button>
          <button disabled={lines.length === 0} onClick={clearLines}>
            Bersihkan
          </button>
          {notice && <span className="hint">{notice}</span>}
        </div>
      </section>

      <section className="card">
        <h2>API key Gemini</h2>
        {status.hasApiKey ? (
          <div className="row">
            <code>{status.apiKeyMasked}</code>
            <button disabled={running} onClick={() => run(clearApiKey).then((s) => s && setStatus(s))}>
              Hapus
            </button>
          </div>
        ) : (
          <div className="row">
            <input
              type="password"
              placeholder="Tempel API key dari AI Studio"
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
            />
            <button
              disabled={!keyInput.trim()}
              onClick={() =>
                run(() => setApiKey(keyInput)).then((s) => {
                  if (s) {
                    setStatus(s);
                    setKeyInput("");
                  }
                })
              }
            >
              Simpan
            </button>
          </div>
        )}
      </section>

      <section className="card">
        <h2>Hotkey</h2>
        <table className="keys">
          <tbody>
            {SHORTCUTS.map(([k, d]) => (
              <tr key={k}>
                <td>
                  <kbd>{k}</kbd>
                </td>
                <td>{d}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </main>
  );
}

function SessionPill({ status }: { status: import("./lib/api").SessionState }) {
  const map = {
    idle: ["idle", "Belum mulai"],
    connecting: ["warn", "Menyambung…"],
    live: ["live", "Live"],
    reconnecting: ["warn", "Menyambung ulang"],
    failed: ["fail", "Gagal"],
  } as const;
  const [cls, label] = map[status.state];
  return <span className={`pill ${cls}`}>{label}</span>;
}
