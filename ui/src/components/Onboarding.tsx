import { useEffect, useState } from "react";
import { Copy } from "lucide-react";
import { Badge, Button, useCopy } from "./ui";
import { useI18n, type MessageKey } from "../i18n";
import { openSystemSettings, refreshDevices, requestMic, type Lang, type Settings } from "../lib/api";
import { LANGS, type ScreenProps } from "../screens/types";

const STEPS = ["welcome", "languages", "models", "mic", "virtual", "meeting", "subtitles", "done"] as const;
type Step = (typeof STEPS)[number];
const INSTALL_CMD = "brew install blackhole-2ch";

/** First-run guide (FR-ONB, UI spec §5.1). Every step can be skipped and reopened from Settings. */
export default function Onboarding({
  status,
  setStatus,
  settings,
  updateSettings,
  run,
  onDone,
}: Pick<ScreenProps, "status" | "setStatus" | "settings" | "updateSettings" | "run"> & { onDone: (openVoice: boolean) => void }) {
  const { t } = useI18n();
  const [i, setI] = useState(0);
  const [copied, copy] = useCopy();
  const step: Step = STEPS[i];

  // Re-check prerequisites when the window regains focus (FR-ONB-4).
  useEffect(() => {
    const onFocus = () => void refreshDevices().then(setStatus).catch(() => undefined);
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [setStatus]);

  const setLang = (patch: Partial<Settings>) => updateSettings((s) => ({ ...s, ...patch }));
  const ok = (good: boolean, label: string) => <Badge tone={good ? "live" : "warn"}>{label}</Badge>;
  const title = (k: MessageKey) => <h1 className="onb-title">{t(k)}</h1>;

  const body = (() => {
    switch (step) {
      case "welcome":
        return (
          <>
            <h1 className="onb-display">{t("onboarding.welcome.title")}</h1>
            <ul className="onb-points">
              <li>{t("onboarding.welcome.points.speak")}</li>
              <li>{t("onboarding.welcome.points.subtitles")}</li>
              <li>{t("onboarding.welcome.points.local")}</li>
            </ul>
          </>
        );
      case "languages":
        return (
          <>
            {title("onboarding.languages.title")}
            <p>{t("onboarding.languages.body")}</p>
            <div className="lang-row">
              <label className="field">
                {t("session.myLang")}
                <select className="select" value={settings.myLang} onChange={(e) => setLang({ myLang: e.target.value as Lang })}>
                  {LANGS.map((l) => <option key={l} value={l}>{t(`langs.${l}`)}</option>)}
                </select>
              </label>
              <label className="field">
                {t("session.theirLang")}
                <select className="select" value={settings.theirLang} onChange={(e) => setLang({ theirLang: e.target.value as Lang })}>
                  {LANGS.map((l) => <option key={l} value={l}>{t(`langs.${l}`)}</option>)}
                </select>
              </label>
            </div>
            <p className="hint">{t("onboarding.languages.translate")}</p>
            <Button onClick={() => run(() => openSystemSettings("languageRegion"))}>{t("onboarding.languages.openTranslate")}</Button>
          </>
        );
      case "models":
        return (
          <>
            {title("onboarding.models.title")}
            <p>{t("onboarding.models.body")}</p>
            {ok(true, t("models.profiles.offline.name"))}
          </>
        );
      case "mic":
        return (
          <>
            {title("onboarding.mic.title")}
            <p>{t("onboarding.mic.body")}</p>
            {status.inputDevice ? ok(true, t("onboarding.mic.current", { name: status.inputDevice })) : ok(false, t("devices.micNone"))}
            <div className="row">
              <Button variant="primary" onClick={() => run(requestMic).then((s) => s && setStatus(s))}>{t("onboarding.mic.allow")}</Button>
              <Button variant="plain" onClick={() => run(() => openSystemSettings("microphone"))}>{t("devices.openSettings")}</Button>
            </div>
          </>
        );
      case "virtual":
        return (
          <>
            {title("onboarding.virtual.title")}
            <p>{t("onboarding.virtual.body")}</p>
            {ok(status.blackholeFound, status.blackholeFound ? t("devices.virtualFound") : t("devices.virtualMissing"))}
            {!status.blackholeFound && (
              <>
                <div className="row">
                  <code>{INSTALL_CMD}</code>
                  <Button icon={Copy} onClick={() => copy(INSTALL_CMD)}>{copied ? t("common.copied") : t("common.copy")}</Button>
                </div>
                <p className="hint">{t("onboarding.virtual.without")}</p>
              </>
            )}
          </>
        );
      case "meeting":
        return (
          <>
            {title("onboarding.meeting.title")}
            <p>{t("onboarding.meeting.body")}</p>
            <ul className="hint stack list">
              <li>{t("devices.zoom")}</li>
              <li>{t("devices.meet")}</li>
              <li>{t("devices.teams")}</li>
            </ul>
          </>
        );
      case "subtitles":
        return (
          <>
            {title("onboarding.subtitles.title")}
            <p>{t("onboarding.subtitles.body")}</p>
            <p className="hint">{t("subtitles.reminderBody")}</p>
            <Button onClick={() => run(() => openSystemSettings("audioCapture"))}>{t("devices.openSettings")}</Button>
          </>
        );
      case "done":
        return (
          <>
            {title("onboarding.done.title")}
            <p>{t("onboarding.done.body")}</p>
            <div className="stack">
              {ok(!!status.inputDevice, status.inputDevice ? t("onboarding.mic.current", { name: status.inputDevice }) : t("devices.micNone"))}
              {ok(status.blackholeFound, status.blackholeFound ? t("devices.virtualFound") : t("devices.virtualMissing"))}
              {ok(true, `${t(`langs.${settings.myLang}`)} → ${t(`langs.${settings.theirLang}`)}`)}
            </div>
          </>
        );
    }
  })();

  const last = i === STEPS.length - 1;
  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-label={t("app.name")}>
      <div className="titlebar-drag" data-tauri-drag-region />
      <div className="onb-card">
        <span className="hint num">{t("onboarding.step", { n: i + 1, total: STEPS.length })}</span>
        <div className="onb-body">{body}</div>
        <div className="row">
          {i > 0 && <Button onClick={() => setI(i - 1)}>{t("onboarding.back")}</Button>}
          <span className="spacer" />
          {last ? (
            <>
              <Button variant="plain" onClick={() => onDone(true)}>{t("onboarding.done.voice")}</Button>
              <Button variant="primary" large onClick={() => onDone(false)}>{t("onboarding.finish")}</Button>
            </>
          ) : (
            <>
              {step !== "welcome" && <Button variant="plain" onClick={() => setI(i + 1)}>{t("onboarding.skip")}</Button>}
              <Button variant="primary" large onClick={() => setI(i + 1)}>{t("onboarding.next")}</Button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

