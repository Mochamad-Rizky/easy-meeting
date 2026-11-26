import { useCallback, useEffect, useState } from "react";
import { Cloud, ExternalLink, HardDrive, Lock } from "lucide-react";
import { Badge, Banner, Button, Confirm, Group, Segmented, SRow, Toggle } from "../components/ui";
import { useI18n } from "../i18n";
import {
  deleteProviderKey,
  listProviders,
  openProviderLink,
  setPrivateMode,
  setProviderKey,
  testProvider,
  type Formality,
  type ProfileId,
  type ProviderOverrides,
  type ProviderSettings,
  type ProviderView,
  type Stage,
} from "../lib/api";
import { formatDecimal } from "../lib/format";
import { applyProfile, missingConsents, missingKeys, usable } from "../lib/profiles";
import type { ScreenProps } from "./types";

const PROFILES: ProfileId[] = ["offline", "balanced", "cloudLive", "custom"];
const EMPTY_OVERRIDES: ProviderOverrides = { mtModel: "", ttsModel: "", ttsVoice: "", s2sModel: "", baseUrl: "" };

export default function ModelsScreen({ status, setStatus, settings, updateSettings, run, navigate }: ScreenProps) {
  const { t, locale } = useI18n();
  const ps = settings.providers;
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const [consentFor, setConsentFor] = useState<{ ids: string[]; next: ProviderSettings } | null>(null);

  const refresh = useCallback(() => run(listProviders).then((p) => p && setProviders(p)), [run]);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  const by = (id: string) => providers.find((p) => p.id === id);
  const nameOf = (id: string) => (id === "apple" ? "Apple" : id === "local" ? t("models.local") : by(id)?.name ?? id);
  const savePs = (next: ProviderSettings) => updateSettings((s) => ({ ...s, providers: next }));
  /** Apply stage choices, asking for consent first for any new cloud provider (FR-PRV-6). */
  const choose = (next: ProviderSettings) => {
    const ids = missingConsents(next, providers);
    if (ids.length > 0) setConsentFor({ ids, next });
    else void savePs(next);
  };
  const forStage = (stage: Stage) => providers.filter((p) => p.stages.includes(stage) && p.id !== "apple");
  const custom = ps.profile === "custom";

  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.models")}</h1>
        <span className="spacer" />
        {status.cloudActive && <Badge tone="warn">{t("overlay.chip.cloud")}</Badge>}
      </header>

      {ps.privateMode && (
        <Banner tone="info" title={t("models.privateOn")} actions={<Button variant="plain" onClick={() => run(() => setPrivateMode(false)).then((s) => s && setStatus(s))}>{t("common.off")}</Button>} />
      )}
      {status.providerNotice && !ps.privateMode && (
        <Banner tone="warn" title={t("models.fallback")}>
          <p className="hint">{t("models.fallbackBody", { detail: t(`errors.${status.providerNotice.code}`) })}</p>
        </Banner>
      )}

      <Group>
        <SRow label={<span className="row"><Lock size={14} strokeWidth={1.5} aria-hidden />{t("models.privateMode")}</span>} hint={t("models.privateModeHint")}>
          <Toggle label={t("models.privateMode")} checked={ps.privateMode} onChange={(on) => run(() => setPrivateMode(on)).then((s) => s && setStatus(s))} />
        </SRow>
      </Group>

      <Group title={t("models.profileTitle")}>
        <div className="profiles" role="radiogroup" aria-label={t("models.profileTitle")}>
          {PROFILES.map((id) => {
            const preview = applyProfile(ps, id, providers);
            const needsKey = id !== "custom" && missingKeys(preview, providers).length > 0;
            return (
              <button
                key={id}
                type="button"
                role="radio"
                aria-checked={ps.profile === id}
                className="profile-card"
                onClick={() => choose(preview)}
              >
                <span className="profile-name">{t(`models.profiles.${id}.name`)}</span>
                <span className="hint">{t(`models.profiles.${id}.body`)}</span>
                <span className="profile-facts">
                  <span>{t("models.privacyLabel")}: {t(`models.profiles.${id}.privacy`)}</span>
                  <span>{t("models.costLabel")}: {t(`models.profiles.${id}.cost`)}</span>
                </span>
                {needsKey && <Badge tone="warn">{t("models.needsKey")}</Badge>}
              </button>
            );
          })}
        </div>
      </Group>

      <Group title={t("models.stagesTitle")}>
        {!custom && (
          <div className="group-pad">
            <p className="hint">{t("models.stagesReadOnly")}</p>
          </div>
        )}
        <SRow label={t("models.stageS2s")} hint={t("models.stageS2sHint")}>
          <StageSelect
            label={t("models.stageS2s")}
            value={ps.outS2s}
            disabled={!custom}
            options={[{ id: "", label: t("models.none") }, ...forStage("s2s").map((p) => ({ id: p.id, label: p.name, cloud: p.cloud, ready: usable(p) }))]}
            onChange={(outS2s) => choose({ ...ps, outS2s })}
          />
        </SRow>
        <SRow label={t("models.stageMt")}>
          <StageSelect
            label={t("models.stageMt")}
            value={ps.outMt}
            disabled={!custom || !!ps.outS2s}
            options={[{ id: "apple", label: "Apple Translation" }, ...forStage("mt").map((p) => ({ id: p.id, label: p.name, cloud: p.cloud, ready: usable(p) }))]}
            onChange={(outMt) => choose({ ...ps, outMt })}
          />
        </SRow>
        <SRow label={t("models.stageTts")}>
          <StageSelect
            label={t("models.stageTts")}
            value={ps.outTts}
            disabled={!custom || !!ps.outS2s}
            options={[{ id: "local", label: t("models.ttsLocal") }, ...forStage("tts").map((p) => ({ id: p.id, label: p.name, cloud: p.cloud, ready: usable(p) }))]}
            onChange={(outTts) => choose({ ...ps, outTts })}
          />
        </SRow>
        <SRow label={t("models.formality")} hint={t("models.formalityHint")}>
          <Segmented
            label={t("models.formality")}
            value={ps.formality}
            onChange={(formality: Formality) => savePs({ ...ps, formality })}
            options={(["normal", "polite", "veryPolite"] as Formality[]).map((f) => ({ value: f, label: t(`models.formalities.${f}`) }))}
          />
        </SRow>
        <SRow label={t("models.context")} hint={t("models.contextHint")}>
          <select className="select" aria-label={t("models.context")} value={ps.contextUtterances} onChange={(e) => savePs({ ...ps, contextUtterances: Number(e.target.value) })}>
            {[0, 1, 2, 3, 5, 8].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </SRow>
      </Group>

      <Group title={t("models.providersTitle")}>
        {providers
          .filter((p) => p.id !== "apple")
          .map((p) =>
            editing === p.id ? (
              <ProviderEditor
                key={p.id}
                p={p}
                ps={ps}
                onSave={savePs}
                onProviders={setProviders}
                onDone={() => setEditing(null)}
                run={run}
              />
            ) : (
              <SRow
                key={p.id}
                label={
                  <span className="row">
                    {p.cloud ? <Cloud size={14} strokeWidth={1.5} aria-label={t("models.cloud")} /> : <HardDrive size={14} strokeWidth={1.5} aria-label={t("models.local")} />}
                    {p.name}
                  </span>
                }
                hint={p.maskedKey ? t("models.keySaved", { mask: p.maskedKey }) : p.needsKey ? t("models.noKey") : t("models.noKeyNeeded")}
              >
                <Badge tone={usable(p) ? "live" : "neutral"}>{usable(p) ? t("voice.engine.ready") : t("models.noKey")}</Badge>
                <Button onClick={() => setEditing(p.id)}>{t("models.configure")}</Button>
              </SRow>
            ),
          )}
      </Group>

      <Group title={t("models.localTitle")}>
        <SRow label="Apple" hint={t("models.appleLocal")}>
          <Badge tone="live">{t("voice.engine.ready")}</Badge>
        </SRow>
        <SRow label="Qwen3-TTS" hint={t("models.qwenLocal")}>
          <Badge tone={status.voice.engine.state === "ready" ? "live" : "neutral"}>{t(`voice.engine.${status.voice.engine.state}`)}</Badge>
          <Button variant="plain" onClick={() => navigate("voice")}>{t("models.openVoice")}</Button>
        </SRow>
      </Group>

      <Group title={t("models.usageTitle")}>
        <UsageRows usage={status.usage} nameOf={nameOf} locale={locale} />
        <div className="group-pad">
          <p className="hint">{t("models.usageHint")}</p>
        </div>
      </Group>

      <Confirm
        open={consentFor !== null}
        title={t("models.consentTitle", { name: consentFor ? consentFor.ids.map(nameOf).join(", ") : "" })}
        body={t("models.consentBody", { name: consentFor ? consentFor.ids.map(nameOf).join(", ") : "" })}
        confirmLabel={t("models.consentConfirm")}
        onCancel={() => setConsentFor(null)}
        onConfirm={() => {
          if (!consentFor) return;
          const now = new Date().toISOString();
          const consents = { ...consentFor.next.consents };
          for (const id of consentFor.ids) consents[id] = now;
          void savePs({ ...consentFor.next, consents });
          setConsentFor(null);
        }}
      />
    </div>
  );
}

function StageSelect({
  label,
  value,
  options,
  onChange,
  disabled,
}: {
  label: string;
  value: string;
  options: { id: string; label: string; cloud?: boolean; ready?: boolean }[];
  onChange: (id: string) => void;
  disabled?: boolean;
}) {
  const { t } = useI18n();
  return (
    <select className="select" aria-label={label} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value)}>
      {options.map((o) => (
        <option key={o.id} value={o.id}>
          {o.label}
          {o.cloud ? ` · ${t("models.cloud")}` : ""}
          {o.ready === false ? ` · ${t("models.needsKey")}` : ""}
        </option>
      ))}
    </select>
  );
}

function UsageRows({ usage, nameOf, locale }: { usage: ScreenProps["status"]["usage"]; nameOf: (id: string) => string; locale: "id" | "en" }) {
  const { t } = useI18n();
  const rows: [string, string, string][] = [
    ...Object.entries(usage.mtChars).map(([id, n]): [string, string, string] => [id, t("models.stageMt"), t("models.usageChars", { n: n.toLocaleString(locale) })]),
    ...Object.entries(usage.ttsChars).map(([id, n]): [string, string, string] => [id, t("models.stageTts"), t("models.usageChars", { n: n.toLocaleString(locale) })]),
    ...Object.entries(usage.s2sSeconds).map(([id, n]): [string, string, string] => [id, t("models.stageS2s"), t("models.usageSeconds", { n: formatDecimal(n, locale) })]),
  ];
  if (rows.length === 0) return <p className="empty">{t("models.usageEmpty")}</p>;
  return (
    <>
      {rows.map(([id, stage, amount]) => (
        <SRow key={`${id}-${stage}`} label={nameOf(id)} hint={stage}>
          <span className="num">{amount}</span>
        </SRow>
      ))}
    </>
  );
}

function ProviderEditor({
  p,
  ps,
  onSave,
  onProviders,
  onDone,
  run,
}: {
  p: ProviderView;
  ps: ProviderSettings;
  onSave: (ps: ProviderSettings) => Promise<void>;
  onProviders: (p: ProviderView[]) => void;
  onDone: () => void;
  run: ScreenProps["run"];
}) {
  const { t } = useI18n();
  const [key, setKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [tested, setTested] = useState(false);
  const over = ps.overrides[p.id] ?? EMPTY_OVERRIDES;
  const isCustom = p.id === "custom";
  const setOver = (patch: Partial<ProviderOverrides>) => onSave({ ...ps, overrides: { ...ps.overrides, [p.id]: { ...over, ...patch } } });
  const setCustom = (patch: Partial<ProviderSettings["custom"]>) => onSave({ ...ps, custom: { ...ps.custom, ...patch } });

  const field = (label: string, value: string, def: string, onChange: (v: string) => void) => (
    <SRow label={label} hint={def ? t("models.defaultValue", { v: def }) : undefined}>
      <input className="input" aria-label={label} value={value} placeholder={def} spellCheck={false} onChange={(e) => onChange(e.target.value)} />
    </SRow>
  );

  return (
    <div className="editor">
      <SRow label={<span>{p.name}</span>}>
        <Button variant="primary" onClick={onDone}>{t("models.done")}</Button>
      </SRow>
      {isCustom && (
        <>
          {field(t("models.customName"), ps.custom.name, "", (name) => setCustom({ name }))}
          {field(t("models.baseUrl"), ps.custom.baseUrl, "https://…/v1", (baseUrl) => setCustom({ baseUrl }))}
          {field(t("models.mtModel"), ps.custom.model, "", (model) => setCustom({ model }))}
          <SRow label={t("models.customNeedsKey")}>
            <Toggle label={t("models.customNeedsKey")} checked={ps.custom.needsKey} onChange={(needsKey) => setCustom({ needsKey })} />
          </SRow>
        </>
      )}
      {(p.needsKey || isCustom) && (
        <SRow label={t("models.apiKey")} hint={p.maskedKey ? t("models.keySaved", { mask: p.maskedKey }) : t("models.apiKeyHint")}>
          <input
            className="input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            aria-label={t("models.apiKey")}
            value={key}
            onChange={(e) => setKey(e.target.value)}
          />
          <Button
            disabled={!key.trim()}
            onClick={() =>
              run(() => setProviderKey(p.id, key)).then((list) => {
                if (list) {
                  onProviders(list);
                  setKey("");
                  setTested(false);
                }
              })
            }
          >
            {t("models.saveKey")}
          </Button>
          {p.maskedKey && (
            <Button variant="destructive" onClick={() => run(() => deleteProviderKey(p.id)).then((list) => list && onProviders(list))}>
              {t("models.deleteKey")}
            </Button>
          )}
        </SRow>
      )}
      {!isCustom && p.id !== "ollama" && p.stages.includes("mt") && p.defaultMtModel && field(t("models.mtModel"), over.mtModel, p.defaultMtModel, (mtModel) => setOver({ mtModel }))}
      {p.id === "ollama" && (
        <>
          {field(t("models.baseUrl"), over.baseUrl, "http://localhost:11434/v1", (baseUrl) => setOver({ baseUrl }))}
          {field(t("models.mtModel"), over.mtModel, p.defaultMtModel, (mtModel) => setOver({ mtModel }))}
        </>
      )}
      {p.stages.includes("tts") && (
        <>
          {field(t("models.ttsModel"), over.ttsModel, p.defaultTtsModel, (ttsModel) => setOver({ ttsModel }))}
          {field(t("models.ttsVoice"), over.ttsVoice, p.defaultTtsVoice, (ttsVoice) => setOver({ ttsVoice }))}
        </>
      )}
      {p.stages.includes("s2s") && field(t("models.s2sModel"), over.s2sModel, p.defaultS2sModel, (s2sModel) => setOver({ s2sModel }))}
      <div className="group-pad row">
        <Button
          loading={testing}
          disabled={!usable(p) && !isCustom}
          onClick={async () => {
            setTesting(true);
            setTested(false);
            const r = await run(() => testProvider(p.id).then(() => true));
            setTesting(false);
            setTested(r === true);
          }}
        >
          {testing ? t("models.testing") : t("models.testKey")}
        </Button>
        {tested && <span className="hint" role="status">{t("models.testOk")}</span>}
        <span className="spacer" />
        {p.keyUrl && (
          <Button variant="plain" icon={ExternalLink} onClick={() => run(() => openProviderLink(p.id, "key"))}>
            {t("models.getKey")}
          </Button>
        )}
        {p.privacyUrl && (
          <Button variant="plain" icon={ExternalLink} onClick={() => run(() => openProviderLink(p.id, "privacy"))}>
            {t("models.privacyPolicy")}
          </Button>
        )}
      </div>
    </div>
  );
}
