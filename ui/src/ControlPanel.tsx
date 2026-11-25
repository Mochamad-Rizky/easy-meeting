import { useState } from "react";
import { clearApiKey, setApiKey } from "./lib/api";
import { useStatus } from "./lib/useStatus";

export default function ControlPanel() {
  const [status, setStatus] = useStatus();
  const [keyInput, setKeyInput] = useState("");
  const [error, setError] = useState<string | null>(null);

  if (!status) return <main className="panel">Memuat…</main>;

  const saveKey = async () => {
    try {
      setStatus(await setApiKey(keyInput));
      setKeyInput("");
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <main className="panel">
      <h1>Easy Meeting</h1>
      <section className="card">
        <h2>API key Gemini</h2>
        {status.hasApiKey ? (
          <div className="row">
            <code>{status.apiKeyMasked}</code>
            <button onClick={async () => setStatus(await clearApiKey())}>Hapus</button>
          </div>
        ) : (
          <div className="row">
            <input
              type="password"
              placeholder="Tempel API key dari AI Studio"
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
            />
            <button disabled={!keyInput.trim()} onClick={saveKey}>
              Simpan
            </button>
          </div>
        )}
        {(error || status.lastError) && <p className="error">{error ?? status.lastError}</p>}
      </section>
    </main>
  );
}
