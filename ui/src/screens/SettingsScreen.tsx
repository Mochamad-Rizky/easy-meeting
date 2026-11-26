import { useState } from "react";
import { Button, Group, Segmented, SRow, Toggle, useCopy } from "../components/ui";
import { useI18n } from "../i18n";
import { getDiagnostics, openFolder, setOverlayVisible, type Lang, type OverlaySettings, type Settings } from "../lib/api";
import { LANGS, type ScreenProps } from "./types";

type Tab = "general" | "overlay" | "privacy" | "advanced";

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
        options={(["general", "overlay", "privacy", "advanced"] as Tab[]).map((v) => ({ value: v, label: t(`settings.${v}`) }))}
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
          <SRow label={t("settings.hideFromShare")} hint={t("settings.hideFromShareHint")}>
            <Toggle label={t("settings.hideFromShare")} checked={o.hideFromScreenShare} onChange={(hideFromScreenShare) => setOv({ hideFromScreenShare })} />
          </SRow>
          <SRow label={t("settings.clickThrough")} hint={t("settings.clickThroughHint")}>
            <Toggle label={t("settings.clickThrough")} checked={o.clickThrough} onChange={(clickThrough) => setOv({ clickThrough })} />
          </SRow>
        </Group>
      )}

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
