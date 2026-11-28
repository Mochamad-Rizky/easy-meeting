import { useCallback, useEffect, useState } from "react";
import { Download, Trash2 } from "lucide-react";
import { Badge, Button, Confirm, ErrorBanner, Group, SRow } from "../components/ui";
import { useI18n } from "../i18n";
import {
  cancelVoiceModelInstall,
  installVoiceModel,
  listVoiceModels,
  removeVoicePackages,
  setVoiceModel,
  uninstallVoiceModel,
  type AppStatus,
  type VoiceModel,
  type VoiceModels as Catalog,
} from "../lib/api";
import { formatBytes } from "../lib/format";
import type { ScreenProps } from "./types";

const RECOMMENDED = "mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit";

export const modelName = (m: Pick<VoiceModel, "family" | "params" | "quant">) => `${m.family} ${m.params} · ${m.quant}`;

type Pending = { kind: "install" | "uninstall"; model: VoiceModel } | { kind: "packages" } | null;

/** Catalog of local voice models: install, remove, and pick the one the engine uses. */
export default function VoiceModels({ status, setStatus, run }: Pick<ScreenProps, "status" | "setStatus" | "run">) {
  const { t, locale } = useI18n();
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [pending, setPending] = useState<Pending>(null);
  const v = status.voice;
  const dl = v.download;
  const downloading = dl !== null && dl.error === null;
  const size = (n: number) => formatBytes(n, locale);
  const apply = (f: () => Promise<AppStatus>) => run(f).then((s) => s && setStatus(s));

  const refresh = useCallback(() => run(listVoiceModels).then((c) => c && setCatalog(c)), [run]);
  // Disk facts change when a download ends and when the engine (re)installs packages.
  useEffect(() => {
    void refresh();
  }, [refresh, downloading, dl?.error, v.engine.state]);

  const row = (m: VoiceModel) => {
    const active = v.model === m.id;
    const mine = dl?.model === m.id;
    const partial = !m.installed && m.diskBytes > 0 && !mine;
    const hint = [
      t(`voice.models.tiers.${m.tier}`),
      mine && downloading ? t("voice.models.downloading", { n: dl.percent }) : partial ? t("voice.models.partial", { size: size(m.diskBytes), total: size(m.sizeBytes) }) : t("voice.models.size", { size: size(m.sizeBytes) }),
    ].join(" ");
    return (
      <SRow
        key={m.id}
        label={
          <span className="row">
            {modelName(m)}
            {m.id === RECOMMENDED && <Badge tone="ai">{t("voice.models.recommended")}</Badge>}
            {active && <Badge tone="live">{t("voice.models.inUse")}</Badge>}
            {m.installed && !active && <Badge>{t("voice.models.installed")}</Badge>}
          </span>
        }
        hint={hint}
      >
        {mine && downloading ? (
          <>
            <progress className="progress" max={100} value={dl.percent} aria-label={t("voice.models.downloading", { n: dl.percent })} />
            <Button onClick={() => apply(cancelVoiceModelInstall)}>{t("common.cancel")}</Button>
          </>
        ) : (
          <>
            {m.installed && !active && <Button onClick={() => apply(() => setVoiceModel(m.id))}>{t("voice.models.use")}</Button>}
            {!m.installed && (
              <Button icon={Download} disabled={downloading} onClick={() => setPending({ kind: "install", model: m })}>
                {partial ? t("voice.models.resume") : t("voice.models.install")}
              </Button>
            )}
            {m.diskBytes > 0 && (
              <Button
                variant="plain"
                icon={Trash2}
                aria-label={`${t("voice.models.uninstall")} ${modelName(m)}`}
                title={t("voice.models.uninstall")}
                onClick={() => setPending({ kind: "uninstall", model: m })}
              />
            )}
          </>
        )}
      </SRow>
    );
  };

  const confirmText = (() => {
    if (!pending) return { title: "", body: "", label: "" };
    if (pending.kind === "packages")
      return { title: t("voice.models.removePackagesTitle"), body: t("voice.models.removePackagesBody", { size: size(catalog?.packagesBytes ?? 0) }), label: t("voice.models.removePackages") };
    const name = modelName(pending.model);
    if (pending.kind === "install")
      return { title: t("voice.models.installTitle", { name }), body: t("voice.models.installBody", { size: size(pending.model.sizeBytes - pending.model.diskBytes) }), label: t("voice.models.install") };
    const inUse = v.model === pending.model.id && v.engine.state !== "off" && v.engine.state !== "failed";
    return {
      title: t("voice.models.uninstallTitle", { name }),
      body: [t("voice.models.uninstallBody", { size: size(pending.model.diskBytes) }), inUse ? t("voice.models.uninstallActive") : ""].join(" ").trim(),
      label: t("voice.models.uninstall"),
    };
  })();

  return (
    <Group title={t("voice.models.title")}>
      <div className="group-pad">
        <p className="hint">{t("voice.models.hint")}</p>
      </div>
      {catalog?.models.map(row)}
      {dl?.error && (
        <div className="group-pad">
          <ErrorBanner error={dl.error} onClose={() => apply(cancelVoiceModelInstall)} />
        </div>
      )}
      <SRow
        label={t("voice.models.packages")}
        hint={catalog && catalog.packagesBytes > 0 ? t("voice.models.packagesHint", { size: size(catalog.packagesBytes) }) : t("voice.models.packagesNone")}
      >
        {catalog && catalog.packagesBytes > 0 && (
          <Button variant="destructive" onClick={() => setPending({ kind: "packages" })}>{t("voice.models.removePackages")}</Button>
        )}
      </SRow>

      <Confirm
        open={pending !== null}
        title={confirmText.title}
        body={confirmText.body}
        confirmLabel={confirmText.label}
        destructive={pending?.kind !== "install"}
        onCancel={() => setPending(null)}
        onConfirm={() => {
          const p = pending;
          setPending(null);
          if (!p) return;
          const action =
            p.kind === "packages" ? removeVoicePackages : p.kind === "install" ? () => installVoiceModel(p.model.id) : () => uninstallVoiceModel(p.model.id);
          void apply(action).then(refresh);
        }}
      />
    </Group>
  );
}
