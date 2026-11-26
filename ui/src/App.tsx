import { useCallback, useEffect, useState, type ComponentType } from "react";
import { AudioLines, Cable, Cpu, Info, Radio, ScrollText, Settings as SettingsIcon, type LucideIcon } from "lucide-react";
import { Banner, Button, Confirm, ErrorBanner, Toast, type ToastState } from "./components/ui";
import { I18nProvider, resolveLocale, useI18n } from "./i18n";
import { onConfirmQuit, quitApp, toAppError, type AppError } from "./lib/api";
import { useSettings } from "./lib/useSettings";
import { useStatus } from "./lib/useStatus";
import { useTranscript } from "./lib/useTranscript";
import Onboarding from "./components/Onboarding";
import AboutScreen from "./screens/AboutScreen";
import DevicesScreen from "./screens/DevicesScreen";
import ModelsScreen from "./screens/ModelsScreen";
import SessionScreen, { SessionBadge } from "./screens/SessionScreen";
import SettingsScreen from "./screens/SettingsScreen";
import TranscriptScreen from "./screens/TranscriptScreen";
import VoiceScreen from "./screens/VoiceScreen";
import type { ScreenId, ScreenProps } from "./screens/types";

const NAV: { id: ScreenId; icon: LucideIcon; Screen: ComponentType<ScreenProps> }[] = [
  { id: "session", icon: Radio, Screen: SessionScreen },
  { id: "transcript", icon: ScrollText, Screen: TranscriptScreen },
  { id: "voice", icon: AudioLines, Screen: VoiceScreen },
  { id: "models", icon: Cpu, Screen: ModelsScreen },
  { id: "devices", icon: Cable, Screen: DevicesScreen },
  { id: "settings", icon: SettingsIcon, Screen: SettingsScreen },
  { id: "about", icon: Info, Screen: AboutScreen },
];

export default function App() {
  const [status, setStatus] = useStatus();
  const [settings, updateSettings] = useSettings();
  if (!status || !settings) return null;
  return (
    <I18nProvider locale={resolveLocale(settings.uiLanguage, navigator.language)}>
      <Shell status={status} setStatus={setStatus} settings={settings} updateSettings={updateSettings} />
    </I18nProvider>
  );
}

function Shell(props: Pick<ScreenProps, "status" | "setStatus" | "settings" | "updateSettings">) {
  const { t } = useI18n();
  const { status } = props;
  const [screen, setScreen] = useState<ScreenId>("session");
  const [lines, clearLines] = useTranscript(Infinity);
  const [error, setError] = useState<AppError | null>(null);
  const [dismissed, setDismissed] = useState<string | null>(null);
  const [toast, setToast] = useState<ToastState | null>(null);
  const [confirmQuit, setConfirmQuit] = useState(false);
  useEffect(() => {
    const un = onConfirmQuit(() => setConfirmQuit(true));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const run = useCallback(async <T,>(f: () => Promise<T>): Promise<T | undefined> => {
    setError(null);
    try {
      return await f();
    } catch (e) {
      setError(toAppError(e));
      return undefined;
    }
  }, []);

  // ⌘1…⌘7 switch screens, ⌘, opens Settings (UI spec §4.2).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.metaKey || e.altKey || e.ctrlKey) return;
      const n = Number(e.key);
      if (n >= 1 && n <= NAV.length) setScreen(NAV[n - 1].id);
      else if (e.key === ",") setScreen("settings");
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const backendError = status.lastError && JSON.stringify(status.lastError) !== dismissed ? status.lastError : null;
  const shown = error ?? backendError;
  const needsAttention: Partial<Record<ScreenId, boolean>> = {
    devices: !status.blackholeFound || !status.inputDevice,
    voice: status.voice.engine.state === "failed",
    models: status.providerNotice !== null && !status.privateMode,
  };
  const { Screen } = NAV.find((n) => n.id === screen)!;
  const screenProps: ScreenProps = {
    ...props,
    lines,
    clearLines,
    navigate: setScreen,
    run,
    showError: setError,
    toast: setToast,
  };

  return (
    <div className="app">
      <div className="titlebar-drag" data-tauri-drag-region />
      <nav className="sidebar" aria-label={t("nav.label")}>
        <div className="nav">
          {NAV.map(({ id, icon: Icon }, i) => (
            <button
              key={id}
              type="button"
              className="nav-item"
              aria-current={screen === id ? "page" : undefined}
              title={`${t(`nav.${id}`)} (⌘${i + 1})`}
              onClick={() => setScreen(id)}
            >
              <Icon size={18} strokeWidth={1.5} aria-hidden />
              {t(`nav.${id}`)}
              {needsAttention[id] && <span className="nav-dot" role="img" aria-label="!" />}
            </button>
          ))}
        </div>
        <button type="button" className="sidebar-status" onClick={() => setScreen("session")}>
          <SessionBadge status={status} />
          <span>
            {t("session.whatTheyHear")}: {status.muted ? t("overlay.chip.muted") : t(`modes.${status.mode}`)}
          </span>
        </button>
      </nav>
      <main className="content">
        {shown && (
          <div className="screen error-slot">
            <ErrorBanner
              error={shown}
              onClose={() => {
                if (error) setError(null);
                else setDismissed(JSON.stringify(status.lastError));
              }}
            />
          </div>
        )}
        {status.providerNotice && !status.privateMode && screen !== "models" && (
          <div className="screen error-slot">
            <Banner tone="warn" title={t("models.fallback")} actions={<Button variant="plain" onClick={() => setScreen("models")}>{t("models.open")}</Button>}>
              <p className="hint">{t("models.fallbackBody", { detail: t(`errors.${status.providerNotice.code}`) })}</p>
            </Banner>
          </div>
        )}
        <Screen {...screenProps} />
      </main>
      <Toast toast={toast} onDone={() => setToast(null)} />
      {!props.settings.onboardingDone && (
        <Onboarding
          {...props}
          run={run}
          onDone={(openVoice) => {
            void props.updateSettings((s) => ({ ...s, onboardingDone: true }));
            if (openVoice) setScreen("voice");
          }}
        />
      )}
      <Confirm
        open={confirmQuit}
        title={t("app.quitTitle")}
        body={t("app.quitBody")}
        confirmLabel={t("app.quitConfirm")}
        destructive
        onCancel={() => setConfirmQuit(false)}
        onConfirm={() => void quitApp()}
      />
    </div>
  );
}
