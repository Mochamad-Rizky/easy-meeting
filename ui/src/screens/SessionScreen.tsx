import { useEffect, useState } from "react";
import { Confirm, Toggle } from "../components/ui";
import { ArrowLeftRight, Square } from "lucide-react";
import { Badge, Banner, Button, Group, Segmented, SRow, type Tone } from "../components/ui";
import { Utterance } from "../components/Utterance";
import { useI18n } from "../i18n";
import {
  cancelPlayback,
  meetingApps,
  setSubtitles,
  type MeetingApp,
  setMode,
  setMuted,
  setPace,
  setTalking,
  setTalkMode,
  type TalkMode,
  startSession,
  stopSession,
  toggleMyLang,
  type Lang,
  type OutgoingMode,
  type Pace,
} from "../lib/api";
import { formatClock, formatDecimal } from "../lib/format";
import { whatTheyHear } from "../lib/hear";
import { PROVIDER_NAMES } from "../lib/providerNames";
import { useNow } from "../lib/useNow";
import { LANGS, type ScreenProps } from "./types";

const STATE_TONE: Record<string, Tone> = { idle: "neutral", connecting: "warn", live: "live", failed: "danger" };

export function SessionBadge({ status }: { status: ScreenProps["status"] }) {
  const { t } = useI18n();
  const live = status.session.state === "live";
  const now = useNow(live);
  const st = status.session.state;
  return (
    <Badge tone={STATE_TONE[st]}>
      {t(`sessionState.${st}`)}
      {live && status.sessionStartedMs !== null && <span className="num"> {formatClock(now - status.sessionStartedMs)}</span>}
    </Badge>
  );
}

export default function SessionScreen({ status, setStatus, settings, updateSettings, lines, navigate, run }: ScreenProps) {
  const { t, locale } = useI18n();
  const running = status.session.state === "live" || status.session.state === "connecting";
  const [myLang, setMyLang] = useState<Lang>(settings.myLang);
  const [theirLang, setTheirLang] = useState<Lang>(settings.theirLang);
  const [busy, setBusy] = useState(false);
  const [apps, setApps] = useState<MeetingApp[]>([]);
  const [remind, setRemind] = useState(false);
  useEffect(() => {
    meetingApps().then(setApps).catch(() => setApps([]));
  }, []);

  useEffect(() => {
    if (!running) {
      setMyLang(settings.myLang);
      setTheirLang(settings.theirLang);
    }
  }, [running, settings.myLang, settings.theirLang]);

  const act = async <T,>(f: () => Promise<T>) => {
    setBusy(true);
    const r = await run(f);
    setBusy(false);
    return r;
  };
  const apply = (f: () => Promise<ScreenProps["status"]>) => run(f).then((s) => s && setStatus(s));

  const hear = whatTheyHear(status, settings.passthroughWhenIdle, settings.providers);
  const ps = settings.providers;
  const providerName = (id: string) => (id === "local" ? t("models.local") : id === "custom" ? ps.custom.name || "Custom" : PROVIDER_NAMES[id] ?? id);
  const modelSummary = ps.privateMode
    ? t("models.privateOn")
    : ps.outS2s
      ? t("models.summaryLive", { s2s: providerName(ps.outS2s) })
      : t("models.summary", { mt: providerName(ps.outMt), tts: providerName(ps.outTts) });
  const langOption = (l: Lang) => (
    <option key={l} value={l}>
      {t(`langs.${l}`)}
    </option>
  );
  const liveLangs: Lang[] = [settings.myLang, settings.secondaryLang].filter((l, i, a) => a.indexOf(l) === i);
  const recent = lines.slice(-4);
  const startMs = status.sessionStartedMs ?? lines[0]?.atMs ?? 0;

  const modes: OutgoingMode[] = ["off", "text", "voice"];
  const paces: Pace[] = ["live", "sentence"];

  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.session")}</h1>
        <span className="spacer" />
        <SessionBadge status={status} />
      </header>

      {!status.blackholeFound && (
        <Banner tone="warn" title={t("banners.noVirtualMic.title")} actions={
          <Button variant="plain" onClick={() => navigate("devices")}>{t("banners.noVirtualMic.action")}</Button>
        }>
          <p className="hint">{t("banners.noVirtualMic.body")}</p>
        </Banner>
      )}
      {status.speakerWarning && (
        <Banner tone="warn" title={t("banners.headphones.title")}>
          <p className="hint">{t("banners.headphones.body")}</p>
        </Banner>
      )}

      <Group padded>
        <div className="lang-row">
          <label className="field">
            {t("session.myLang")}
            {running ? (
              <select className="select" value={status.myLang} onChange={(e) => e.target.value !== status.myLang && apply(toggleMyLang)}>
                {liveLangs.map(langOption)}
              </select>
            ) : (
              <select className="select" value={myLang} onChange={(e) => setMyLang(e.target.value as Lang)}>
                {LANGS.map(langOption)}
              </select>
            )}
          </label>
          <Button
            icon={ArrowLeftRight}
            aria-label={t("session.swap")}
            title={running ? t("session.theirLangLocked") : t("session.swap")}
            disabled={running}
            onClick={() => {
              setMyLang(theirLang);
              setTheirLang(myLang);
            }}
          />
          <label className="field" title={running ? t("session.theirLangLocked") : undefined}>
            {t("session.theirLang")}
            <select className="select" value={running ? status.theirLang : theirLang} disabled={running} onChange={(e) => setTheirLang(e.target.value as Lang)}>
              {LANGS.map(langOption)}
            </select>
          </label>
          <span className="spacer" />
          {running ? (
            <Button large icon={Square} loading={busy || status.session.state === "connecting"} onClick={() => act(stopSession).then((s) => s && setStatus(s))}>
              {status.session.state === "connecting" ? t("common.starting") : t("common.stop")}
            </Button>
          ) : (
            <Button large variant="primary" loading={busy} onClick={() => act(() => startSession(myLang, theirLang)).then((s) => s && setStatus(s))}>
              {t("common.start")}
            </Button>
          )}
        </div>
        <p className="hint below">
          {status.dictationDownload !== null
            ? t("dictation.downloading", { lang: t(`langs.${status.myLang}`), percent: status.dictationDownload })
            : running
              ? t("session.myLangLive")
              : "\u00a0"}
        </p>
      </Group>

      <Group title={t("session.whatTheyHear")}>
        <div className="group-pad stack">
          <div className="row">
            <Segmented
              label={t("session.whatTheyHear")}
              value={status.blackholeFound ? status.chosenMode : "text"}
              onChange={(m) => apply(() => setMode(m))}
              options={modes.map((m) => ({
                value: m,
                label: t(`modes.${m}`),
                disabled: !status.blackholeFound && m !== "text",
                title: !status.blackholeFound && m !== "text" ? t("session.modeDisabled") : undefined,
              }))}
            />
            <span className="spacer" />
            {status.muted ? (
              <>
                <Badge tone="danger">{t("session.mutedBadge")}</Badge>
                <Button onClick={() => apply(() => setMuted(false))}>{t("session.unmute")}</Button>
              </>
            ) : (
              <Button onClick={() => apply(() => setMuted(true))}>{t("session.mute")}</Button>
            )}
            <Button title={t("session.cancelSpeechHint")} disabled={!running || status.mode !== "voice"} onClick={() => apply(cancelPlayback)}>
              {t("session.cancelSpeech")}
            </Button>
          </div>
          <p className="hint" aria-live="polite">{t(`hear.${hear.hear}`)}</p>
        </div>
        <SRow label={t("session.talkMode")} hint={status.talkMode === "auto" ? t("session.talkAutoHint") : t("session.talkPttHint")}>
          <Segmented
            label={t("session.talkMode")}
            value={status.talkMode}
            onChange={(m: TalkMode) => apply(() => setTalkMode(m))}
            options={(["auto", "pushToTalk"] as TalkMode[]).map((m) => ({ value: m, label: t(`session.talkModes.${m}`) }))}
          />
        </SRow>
        {status.talkMode === "pushToTalk" && running && (
          <div className="group-pad row talk-row">
            <Button
              large
              variant={status.talking ? "destructive" : "primary"}
              className={status.talking ? "talking" : ""}
              aria-pressed={status.talking}
              onClick={() => apply(() => setTalking(!status.talking))}
            >
              {status.talking ? t("session.doneTalking") : t("session.talk")}
            </Button>
            <p className="hint" aria-live="polite">{status.talking ? t("session.talkingNow") : t("session.talkIdle")}</p>
          </div>
        )}
        <SRow label={t("session.monitor")} hint={t("session.monitorHint")}>
          {settings.monitorVolume > 0 && (
            <input
              type="range"
              min={10}
              max={100}
              step={10}
              aria-label={t("session.monitor")}
              value={Math.round(settings.monitorVolume * 100)}
              onChange={(e) => updateSettings((s) => ({ ...s, monitorVolume: Number(e.target.value) / 100 }))}
            />
          )}
          <Toggle
            label={t("session.monitor")}
            checked={settings.monitorVolume > 0}
            onChange={(on) => updateSettings((s) => ({ ...s, monitorVolume: on ? 0.6 : 0 }))}
          />
        </SRow>
        {status.latency.lastMs !== null && (
          <SRow label={t("session.latency")} hint={t("session.latencyHint")}>
            <span className="num">
              {t("session.latencyValue", {
                last: t("common.seconds", { n: formatDecimal(status.latency.lastMs / 1000, locale) }),
                median: t("common.seconds", { n: formatDecimal((status.latency.medianMs ?? 0) / 1000, locale) }),
              })}
            </span>
          </SRow>
        )}
        <SRow label={t("pace.label")} hint={status.pace === "live" ? t("pace.liveHint") : t("pace.sentenceHint")}>
          <Segmented
            label={t("pace.label")}
            value={status.pace}
            onChange={(p) => apply(() => setPace(p))}
            options={paces.map((p) => ({ value: p, label: t(`pace.${p}`) }))}
          />
        </SRow>
      </Group>

      <Group title={t("subtitles.title")}>
        <SRow label={t("subtitles.toggle")} hint={t("subtitles.hint")}>
          <Toggle
            label={t("subtitles.toggle")}
            checked={settings.subtitles.enabled}
            onChange={(on) =>
              on && !settings.subtitles.remindedAt ? setRemind(true) : apply(() => setSubtitles(on, settings.subtitles.source))
            }
          />
        </SRow>
        <SRow label={t("subtitles.source")} hint={subtitleStatus(status, t)}>
          <select
            className="select"
            aria-label={t("subtitles.source")}
            value={settings.subtitles.source}
            onChange={(e) => apply(() => setSubtitles(settings.subtitles.enabled, e.target.value))}
          >
            <option value="auto">{t("subtitles.auto")}</option>
            {apps.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
          </select>
        </SRow>
      </Group>

      <Group>
        <SRow label={t("nav.models")} hint={modelSummary}>
          {status.cloudActive && !status.privateMode && <Badge tone="warn">{t("overlay.chip.cloud")}</Badge>}
          <Button variant="plain" onClick={() => navigate("models")}>{t("models.open")}</Button>
        </SRow>
      </Group>

      <Group title={t("session.recent")}>
        {recent.length === 0 ? (
          <p className="empty">{t("session.empty")}</p>
        ) : (
          <div className="utterances">
            {recent.map((l) => (
              <Utterance key={`${l.direction}-${l.id}`} line={l} startMs={startMs} />
            ))}
          </div>
        )}
      </Group>
      <Confirm
        open={remind}
        title={t("subtitles.reminderTitle")}
        body={t("subtitles.reminderBody")}
        confirmLabel={t("subtitles.reminderConfirm")}
        onCancel={() => setRemind(false)}
        onConfirm={() => {
          setRemind(false);
          apply(() => setSubtitles(true, settings.subtitles.source));
        }}
      />
      {lines.length > 0 && (
        <div className="row">
          <span className="spacer" />
          <Button variant="plain" onClick={() => navigate("transcript")}>{t("session.seeAll")} →</Button>
        </div>
      )}
    </div>
  );
}

function subtitleStatus(status: ScreenProps["status"], t: ReturnType<typeof useI18n>["t"]): string {
  const lang = t(`langs.${status.theirLang}`);
  const s = status.subtitles;
  switch (s.state) {
    case "off":
      return t("subtitles.state.off");
    case "starting":
      return t("subtitles.state.starting", { lang });
    case "downloading":
      return t("subtitles.state.downloading", { lang, percent: s.percent });
    case "waiting":
      return t("subtitles.state.waiting");
    case "listening":
      return t("subtitles.state.listening", { apps: s.apps.join(", ") });
  }
}
