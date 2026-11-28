import { useEffect, useRef, useState } from "react";
import { FolderOpen, Play, Trash2 } from "lucide-react";
import { Badge, Button, Confirm, ErrorBanner, Group, Segmented, SRow, type Tone } from "../components/ui";
import { useI18n } from "../i18n";
import {
  cancelVoiceRecording,
  deleteVoice,
  openFolder,
  playReference,
  setVoiceSource,
  startVoiceEngine,
  startVoiceRecording,
  stopVoiceEngine,
  stopVoiceRecording,
  testVoice,
  type VoiceEngineState,
} from "../lib/api";
import { formatClock, formatDecimal } from "../lib/format";
import { ENROLL_SCRIPTS, MAX_RECORDING_SECS, MIN_RECORDING_SECS, TEST_TEXT } from "../lib/voice";
import type { ScreenProps } from "./types";
import VoiceModels from "./VoiceModels";

const ENGINE_TONE: Record<VoiceEngineState["state"], Tone> = { off: "neutral", starting: "warn", needsVoice: "warn", ready: "live", failed: "danger" };

export default function VoiceScreen({ status, setStatus, settings, updateSettings, run }: ScreenProps) {
  const { t, locale } = useI18n();
  const v = status.voice;
  const [scriptKey, setScriptKey] = useState<"en" | "id">("en");
  const [elapsed, setElapsed] = useState(0);
  const [savedSecs, setSavedSecs] = useState<number | null>(null);
  const [testing, setTesting] = useState(false);
  const [confirm, setConfirm] = useState<"install" | "delete" | null>(null);
  const finishing = useRef(false);
  const consented = settings.cloneConsentAt !== null;
  const apply = (f: () => Promise<ScreenProps["status"]>) => run(f).then((s) => s && setStatus(s));

  const finish = async () => {
    if (finishing.current) return;
    finishing.current = true;
    const secs = await run(() => stopVoiceRecording(ENROLL_SCRIPTS[scriptKey]));
    finishing.current = false;
    if (secs !== undefined) setSavedSecs(secs);
  };

  useEffect(() => {
    if (!v.recording) return;
    setElapsed(0);
    const started = Date.now();
    const timer = setInterval(() => setElapsed((Date.now() - started) / 1000), 200);
    return () => clearInterval(timer);
  }, [v.recording]);

  // Stop automatically at the maximum length (FR-VOI-6).
  useEffect(() => {
    if (v.recording && elapsed >= MAX_RECORDING_SECS) void finish();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [elapsed, v.recording]);

  const engine = v.engine;
  const engineBody =
    engine.state === "failed" ? null : t(`voice.engine.${engine.state}Body`);

  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.voice")}</h1>
      </header>

      <Group title={t("voice.sourceTitle")}>
        <SRow label={t("voice.sourceLabel")} hint={v.source === "clone" ? t("voice.cloneHint") : t("voice.systemHint")}>
          <Segmented
            label={t("voice.sourceLabel")}
            value={v.source}
            onChange={(src) => apply(() => setVoiceSource(src))}
            options={[
              { value: "system", label: t("voice.system") },
              { value: "clone", label: t("voice.clone") },
            ]}
          />
        </SRow>
        {v.source === "clone" && engine.state !== "ready" && (
          <div className="group-pad">
            <p className="hint">{t("banners.cloneFallback.body")}</p>
          </div>
        )}
      </Group>

      <Group title={t("voice.engineTitle")}>
        <SRow label={<Badge tone={ENGINE_TONE[engine.state]}>{t(`voice.engine.${engine.state}`)}</Badge>} hint={engineBody}>
          {(engine.state === "off" || engine.state === "failed") && (
            <Button onClick={() => setConfirm("install")}>{engine.state === "failed" ? t("common.retry") : t("voice.install")}</Button>
          )}
          {(engine.state === "ready" || engine.state === "needsVoice") && (
            <Button variant="plain" onClick={() => apply(stopVoiceEngine)}>{t("voice.stopEngine")}</Button>
          )}
          {engine.state === "starting" && <span className="spinner" aria-hidden />}
        </SRow>
        {engine.state === "failed" && (
          <div className="group-pad">
            <ErrorBanner error={engine.error} />
          </div>
        )}
      </Group>

      <VoiceModels status={status} setStatus={setStatus} run={run} />

      <Group title={t("voice.recordTitle")}>
        <div className="group-pad stack">
          <label className="consent">
            <input
              type="checkbox"
              checked={consented}
              disabled={v.recording}
              onChange={(e) => updateSettings((s) => ({ ...s, cloneConsentAt: e.target.checked ? new Date().toISOString() : null }))}
            />
            <span>{t("voice.consent")}</span>
          </label>
          <div className="row">
            <label className="field">
              {t("voice.script")}
              <select className="select" value={scriptKey} disabled={v.recording} onChange={(e) => setScriptKey(e.target.value as "en" | "id")}>
                <option value="en">{t("voice.scripts.en.label")}</option>
                <option value="id">{t("voice.scripts.id.label")}</option>
              </select>
            </label>
            <span className="spacer" />
            {v.recording ? (
              <>
                <span className="rec-dot" aria-hidden />
                <span className="num" aria-live="off">
                  {formatClock(elapsed * 1000)} / {formatClock(MAX_RECORDING_SECS * 1000)}
                </span>
                <Button variant="primary" disabled={elapsed < MIN_RECORDING_SECS} title={elapsed < MIN_RECORDING_SECS ? t("voice.minLength") : undefined} onClick={finish}>
                  {t("voice.finish")}
                </Button>
                <Button onClick={() => apply(cancelVoiceRecording)}>{t("common.cancel")}</Button>
              </>
            ) : (
              <Button
                disabled={!consented}
                title={consented ? undefined : t("voice.consentNeeded")}
                onClick={() => {
                  setSavedSecs(null);
                  apply(startVoiceRecording);
                }}
              >
                {v.enrolled ? t("voice.rerecord") : t("voice.record")}
              </Button>
            )}
          </div>
          <blockquote className={`script${v.recording ? " recording" : ""}`}>{ENROLL_SCRIPTS[scriptKey]}</blockquote>
          <p className="hint">
            {t(`voice.scripts.${scriptKey}.hint`)} {t("voice.recordingHint")}
          </p>
          {!consented && <p className="hint">{t("voice.consentNeeded")}</p>}
          {savedSecs !== null && <p className="hint" role="status">{t("voice.saved", { n: formatDecimal(savedSecs, locale) })}</p>}
        </div>
        {v.enrolled && (
          <div className="group-pad row">
            <Button icon={Play} onClick={() => run(playReference)}>{t("voice.playRecording")}</Button>
            <Button
              loading={testing}
              disabled={engine.state !== "ready"}
              onClick={async () => {
                setTesting(true);
                await run(() => testVoice(TEST_TEXT[status.theirLang], status.theirLang));
                setTesting(false);
              }}
            >
              {testing ? t("voice.testing") : t("voice.test")}
            </Button>
            <span className="spacer" />
            <Button variant="destructive" icon={Trash2} onClick={() => setConfirm("delete")}>{t("voice.deleteVoice")}</Button>
          </div>
        )}
        <div className="group-pad row">
          <p className="hint">{v.enrolled ? t("voice.testHint") : t("voice.storedLocally")}</p>
          <span className="spacer" />
          <Button variant="plain" icon={FolderOpen} onClick={() => run(() => openFolder("voice"))}>{t("voice.showInFinder")}</Button>
        </div>
      </Group>

      <Confirm
        open={confirm === "install"}
        title={t("voice.installTitle")}
        body={t("voice.installBody")}
        confirmLabel={t("voice.installConfirm")}
        onCancel={() => setConfirm(null)}
        onConfirm={() => {
          setConfirm(null);
          apply(startVoiceEngine);
        }}
      />
      <Confirm
        open={confirm === "delete"}
        title={t("voice.deleteTitle")}
        body={t("voice.deleteBody")}
        confirmLabel={t("common.delete")}
        destructive
        onCancel={() => setConfirm(null)}
        onConfirm={() => {
          setConfirm(null);
          setSavedSecs(null);
          apply(deleteVoice);
        }}
      />
    </div>
  );
}
