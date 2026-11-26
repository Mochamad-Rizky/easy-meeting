import { Copy } from "lucide-react";
import { Badge, Banner, Button, Group, SRow, Toggle, useCopy } from "../components/ui";
import { useI18n } from "../i18n";
import { openSystemSettings } from "../lib/api";
import type { ScreenProps } from "./types";

const INSTALL_CMD = "brew install blackhole-2ch";

export default function DevicesScreen({ status, settings, updateSettings, run }: ScreenProps) {
  const { t } = useI18n();
  const [copied, copy] = useCopy();
  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.devices")}</h1>
      </header>

      {status.speakerWarning && (
        <Banner tone="warn" title={t("banners.headphones.title")}>
          <p className="hint">{t("banners.headphones.body")}</p>
        </Banner>
      )}

      <Group title={t("devices.micTitle")}>
        <SRow label={t("devices.micCurrent")} hint={status.inputDevice ?? t("devices.micNone")}>
          <Badge tone={status.inputDevice ? "live" : "danger"}>{status.inputDevice ? t("common.on") : t("devices.micNone")}</Badge>
          <Button variant="plain" onClick={() => run(() => openSystemSettings("sound"))}>{t("devices.micChange")}</Button>
        </SRow>
        <SRow label={t("devices.passthrough")} hint={t("devices.passthroughHint")}>
          <Toggle
            label={t("devices.passthrough")}
            checked={settings.passthroughWhenIdle}
            onChange={(on) => updateSettings((s) => ({ ...s, passthroughWhenIdle: on }))}
          />
        </SRow>
      </Group>

      <Group title={t("devices.virtualTitle")}>
        <SRow
          label={<Badge tone={status.blackholeFound ? "live" : "warn"}>{status.blackholeFound ? t("devices.virtualFound") : t("devices.virtualMissing")}</Badge>}
          hint={status.blackholeFound ? t("devices.virtualFoundHint") : t("devices.virtualMissingHint")}
        />
        {!status.blackholeFound && (
          <div className="group-pad row">
            <code>{INSTALL_CMD}</code>
            <Button icon={Copy} onClick={() => copy(INSTALL_CMD)}>{copied ? t("common.copied") : t("common.copy")}</Button>
          </div>
        )}
        <div className="group-pad stack">
          <span className="srow-label">
            <span>{t("devices.meetingApps")}</span>
          </span>
          <ul className="hint stack list">
            <li>{t("devices.zoom")}</li>
            <li>{t("devices.meet")}</li>
            <li>{t("devices.teams")}</li>
          </ul>
        </div>
      </Group>

      <Group title={t("devices.permissionsTitle")}>
        <SRow label={t("devices.micPermission")}>
          <Button onClick={() => run(() => openSystemSettings("microphone"))}>{t("devices.openSettings")}</Button>
        </SRow>
        <SRow label={t("subtitles.permission")} hint={t("subtitles.permissionHint")}>
          <Button onClick={() => run(() => openSystemSettings("audioCapture"))}>{t("devices.openSettings")}</Button>
        </SRow>
      </Group>
    </div>
  );
}
