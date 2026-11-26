import { useEffect, useState } from "react";
import {
  cancelVoiceRecording,
  setVoiceSource,
  startVoiceEngine,
  startVoiceRecording,
  stopVoiceRecording,
  testVoice,
  type AppStatus,
  type Lang,
} from "./lib/api";
import { ENROLL_SCRIPTS, formatSeconds } from "./lib/voice";

const TEST_TEXT: Record<Lang, string> = {
  ja: "承知いたしました。明日の朝、資料をお送りいたします。",
  en: "Sure, I will send you the documents tomorrow morning.",
  id: "Baik, saya kirim dokumennya besok pagi.",
};

function engineLabel(s: AppStatus["voice"]["engine"]): [string, string] {
  switch (s.state) {
    case "off":
      return ["idle", "Mati"];
    case "starting":
      return ["warn", "Menyiapkan… (pertama kali mengunduh ±4 GB)"];
    case "needsVoice":
      return ["warn", "Siap — rekam suara dulu"];
    case "ready":
      return ["live", "Siap"];
    case "failed":
      return ["fail", s.error.code];
  }
}

export default function VoiceCard({
  status,
  setStatus,
  onError,
}: {
  status: AppStatus;
  setStatus: (s: AppStatus) => void;
  onError: (e: string | null) => void;
}) {
  const v = status.voice;
  const [scriptKey, setScriptKey] = useState<"en" | "id">("en");
  const [elapsed, setElapsed] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const [cls, label] = engineLabel(v.engine);
  const script = ENROLL_SCRIPTS[scriptKey];

  useEffect(() => {
    if (!v.recording) return;
    setElapsed(0);
    const started = Date.now();
    const t = setInterval(() => setElapsed((Date.now() - started) / 1000), 200);
    return () => clearInterval(t);
  }, [v.recording]);

  const call = async <T,>(f: () => Promise<T>) => {
    onError(null);
    try {
      return await f();
    } catch (e) {
      onError(JSON.stringify(e));
      return undefined;
    }
  };

  return (
    <section className="card">
      <h2>Suara saya (clone, offline)</h2>
      <div className="row">
        <span className={`pill ${cls}`}>{label}</span>
        {v.engine.state === "off" || v.engine.state === "failed" ? (
          <button onClick={() => call(startVoiceEngine).then((s) => s && setStatus(s))}>Aktifkan mesin suara</button>
        ) : null}
        <span className="spacer" />
        <div className="segmented" role="radiogroup" aria-label="Sumber suara terjemahan">
          {(["system", "clone"] as const).map((src) => (
            <button
              key={src}
              role="radio"
              aria-checked={v.source === src}
              className={v.source === src ? "on" : ""}
              onClick={() => call(() => setVoiceSource(src)).then((s) => s && setStatus(s))}
            >
              {src === "system" ? "Suara sistem" : "Suara saya"}
            </button>
          ))}
        </div>
      </div>
      {v.source === "clone" && v.engine.state !== "ready" && (
        <p className="hint">Sampai mesin suara siap, terjemahan memakai suara sistem macOS.</p>
      )}

      <div className="enroll">
        <div className="row">
          <label>
            Naskah rekaman
            <select value={scriptKey} disabled={v.recording} onChange={(e) => setScriptKey(e.target.value as "en" | "id")}>
              {Object.entries(ENROLL_SCRIPTS).map(([k, s]) => (
                <option key={k} value={k}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
          <span className="spacer" />
          {v.recording ? (
            <>
              <span className="rec-dot" /> <span>{formatSeconds(elapsed)}</span>
              <button className="primary" onClick={() =>
                call(() => stopVoiceRecording(script.text)).then((secs) =>
                  secs !== undefined && setNotice(`Tersimpan (${secs.toFixed(1)} dtk). Suara clone diperbarui.`),
                )
              }>
                Selesai
              </button>
              <button onClick={() => call(cancelVoiceRecording).then((s) => s && setStatus(s))}>Batal</button>
            </>
          ) : (
            <button onClick={() => {
              setNotice(null);
              call(startVoiceRecording).then((s) => s && setStatus(s));
            }}>
              {v.enrolled ? "Rekam ulang" : "Rekam suara"}
            </button>
          )}
        </div>
        <blockquote className={v.recording ? "script reading" : "script"}>{script.text}</blockquote>
        <p className="hint">
          {script.hint} Baca dengan suara biasa di ruangan tenang, 10–25 detik. Rekaman hanya disimpan di Mac ini.
        </p>
        {notice && <p className="hint ok-text">{notice}</p>}
      </div>

      <div className="row">
        <button
          disabled={v.engine.state !== "ready" || testing}
          onClick={async () => {
            setTesting(true);
            await call(() => testVoice(TEST_TEXT[status.theirLang], status.theirLang));
            setTesting(false);
          }}
        >
          {testing ? "Membuat suara…" : "Dengarkan contoh"}
        </button>
        <span className="hint">Diputar di speaker/headphone Anda, tidak dikirim ke meeting.</span>
      </div>
    </section>
  );
}
