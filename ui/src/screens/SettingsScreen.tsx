import { useEffect, useState } from "react";
import { Button, Group, Keycap, Segmented, SRow, Toggle, useCopy } from "../components/ui";
import { useI18n } from "../i18n";
import { getDiagnostics, openFolder, setHotkeys, setOverlayVisible, type BindError, type Lang, type OverlaySettings, type Settings } from "../lib/api";
import { acceleratorFromEvent } from "../lib/format";
import { LANGS, type ScreenProps } from "./types";

type Tab = "general" | "overlay" | "hotkeys" | "privacy" | "advanced";

export default function SettingsScreen({ settings, updateSettings, run }: ScreenProps) {
  const { t } = useI18n();
  const [tab, setTab] = useState<Tab>("general");
  const [copied, copy] = useCopy();
  const set = (patch: Partial<Settings>) => updateSettings((s) => ({ ...s, ...patch }));
  const setOv = (patch: Partial<OverlaySettings>) => updateSettings((s) => ({ ...s, overlay: { ...s.overlay, ...patch } }));
  const o = settings.overlay;

  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.settings")}</h1>
      </header>
      <Segmented
        label={t("nav.settings")}
        value={tab}
        onChange={setTab}
        options={(["general", "overlay", "hotkeys", "privacy", "advanced"] as Tab[]).map((v) => ({ value: v, label: t(`settings.${v}`) }))}
      />

      {tab === "general" && (
        <Group>
          <SRow label={t("settings.uiLanguage")}>
            <select className="select" aria-label={t("settings.uiLanguage")} value={settings.uiLanguage} onChange={(e) => set({ uiLanguage: e.target.value as Settings["uiLanguage"] })}>
              <option value="auto">{t("settings.uiLanguageAuto")}</option>
              <option value="id">Bahasa Indonesia</option>
              <option value="en">English</option>
            </select>
          </SRow>
          <SRow label={t("onboarding.again")}>
            <Button onClick={() => set({ onboardingDone: false })}>{t("settings.open")}</Button>
          </SRow>
          <SRow label={t("settings.secondaryLang")} hint={t("settings.secondaryLangHint")}>
            <select className="select" aria-label={t("settings.secondaryLang")} value={settings.secondaryLang} onChange={(e) => set({ secondaryLang: e.target.value as Lang })}>
              {LANGS.map((l) => (
                <option key={l} value={l}>
                  {t(`langs.${l}`)}
                </option>
              ))}
            </select>
          </SRow>
        </Group>
      )}

      {tab === "overlay" && (
        <Group>
          <SRow label={t("settings.overlay")}>
            <Button onClick={() => run(() => setOverlayVisible(true))}>{t("settings.showOverlay")}</Button>
            <Button onClick={() => run(() => setOverlayVisible(false))}>{t("settings.hideOverlay")}</Button>
          </SRow>
          <SRow label={t("settings.overlayShow")}>
            <Toggle label={t("settings.overlayShow")} checked={o.showOnSessionStart} onChange={(showOnSessionStart) => setOv({ showOnSessionStart })} />
          </SRow>
          <SRow label={t("settings.textSize")}>
            <Segmented
              label={t("settings.textSize")}
              value={o.textSize}
              onChange={(textSize) => setOv({ textSize })}
              options={(["s", "m", "l", "xl"] as const).map((v) => ({ value: v, label: t(`settings.sizes.${v}`) }))}
            />
          </SRow>
          <SRow label={t("settings.opacity")} hint={<span className="num">{Math.round(o.opacity * 100)}%</span>}>
            <input
              type="range"
              min={40}
              max={90}
              step={5}
              aria-label={t("settings.opacity")}
              value={Math.round(o.opacity * 100)}
              onChange={(e) => setOv({ opacity: Number(e.target.value) / 100 })}
            />
          </SRow>
          <SRow label={t("settings.lines")}>
            <select className="select" aria-label={t("settings.lines")} value={o.lines} onChange={(e) => setOv({ lines: Number(e.target.value) })}>
              {[1, 2, 3, 4, 5].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </SRow>
          <SRow label={t("settings.showOriginal")}>
            <Toggle label={t("settings.showOriginal")} checked={o.showOriginal} onChange={(showOriginal) => setOv({ showOriginal })} />
          </SRow>
          <SRow label={t("settings.showLatency")}>
            <Toggle label={t("settings.showLatency")} checked={o.showLatency} onChange={(showLatency) => setOv({ showLatency })} />
          </SRow>
          <SRow label={t("settings.hideFromShare")} hint={t("settings.hideFromShareHint")}>
            <Toggle label={t("settings.hideFromShare")} checked={o.hideFromScreenShare} onChange={(hideFromScreenShare) => setOv({ hideFromScreenShare })} />
          </SRow>
          <SRow label={t("settings.clickThrough")} hint={t("settings.clickThroughHint")}>
            <Toggle label={t("settings.clickThrough")} checked={o.clickThrough} onChange={(clickThrough) => setOv({ clickThrough })} />
          </SRow>
        </Group>
      )}

      {tab === "hotkeys" && <HotkeysTab settings={settings} run={run} />}

      {tab === "privacy" && (
        <Group>
          <SRow label={t("settings.dataFolder")} hint={t("settings.dataFolderHint")}>
            <Button onClick={() => run(() => openFolder("data"))}>{t("settings.open")}</Button>
          </SRow>
          <SRow label={t("settings.logsFolder")} hint={t("settings.logsFolderHint")}>
            <Button onClick={() => run(() => openFolder("logs"))}>{t("settings.open")}</Button>
          </SRow>
        </Group>
      )}

      {tab === "advanced" && (
        <Group>
          <SRow label={t("settings.diagnostics")} hint={t("settings.diagnosticsHint")}>
            <Button
              onClick={async () => {
                const text = await run(getDiagnostics);
                if (text) copy(text);
              }}
            >
              {copied ? t("common.copied") : t("settings.copyDiagnostics")}
            </Button>
          </SRow>
        </Group>
      )}
    </div>
  );
}

const HOTKEY_ORDER = [
  "toggleSession",
  "modeOriginal",
  "modeText",
  "modeVoice",
  "toggleMute",
  "cancelSpeech",
  "toggleMyLang",
  "togglePrivate",
  "toggleTalk",
  "toggleOverlay",
  "toggleClickThrough",
] as const;

const DEFAULT_HOTKEYS: Record<(typeof HOTKEY_ORDER)[number], string> = {
  toggleSession: "Control+Alt+S",
  modeOriginal: "Control+Alt+1",
  modeText: "Control+Alt+2",
  modeVoice: "Control+Alt+3",
  toggleMute: "Control+Alt+M",
  cancelSpeech: "Control+Alt+X",
  toggleMyLang: "Control+Alt+L",
  togglePrivate: "Control+Alt+P",
  toggleTalk: "Control+Alt+Space",
  toggleOverlay: "Control+Alt+H",
  toggleClickThrough: "Control+Alt+O",
};

function HotkeysTab({ settings, run }: { settings: Settings; run: ScreenProps["run"] }) {
  const { t } = useI18n();
  const [recording, setRecording] = useState<string | null>(null);
  const [errors, setErrors] = useState<Record<string, BindError>>({});
  const save = (hotkeys: Record<string, string>) => run(() => setHotkeys(hotkeys)).then((e) => e && setErrors(e));

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") return setRecording(null);
      if (e.key === "Backspace" || e.key === "Delete") {
        setRecording(null);
        return void save({ ...settings.hotkeys, [recording]: "" });
      }
      const acc = acceleratorFromEvent(e);
      if (!acc) return;
      setRecording(null);
      void save({ ...settings.hotkeys, [recording]: acc });
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recording, settings.hotkeys]);

  return (
    <Group>
      <div className="group-pad">
        <p className="hint">{t("hotkeys.hint")}</p>
      </div>
      {HOTKEY_ORDER.map((id) => {
        const acc = settings.hotkeys[id] ?? "";
        const err = errors[id];
        return (
          <SRow key={id} label={t(`hotkeys.actions.${id}`)} hint={err ? <span className="err-text">{t(`hotkeys.errors.${err}`)}</span> : undefined}>
            <Button aria-label={`${t(`hotkeys.actions.${id}`)}: ${acc || t("hotkeys.disabled")}`} onClick={() => setRecording(id)}>
              {recording === id ? t("hotkeys.record") : acc ? <Keycap accelerator={acc} /> : t("hotkeys.disabled")}
            </Button>
          </SRow>
        );
      })}
      <div className="group-pad row">
        <span className="spacer" />
        <Button variant="plain" onClick={() => save({ ...settings.hotkeys, ...DEFAULT_HOTKEYS })}>
          {t("hotkeys.reset")}
        </Button>
      </div>
    </Group>
  );
}
