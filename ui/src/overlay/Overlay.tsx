import { useEffect, useState } from "react";
import { EyeOff } from "lucide-react";
import { I18nProvider, resolveLocale, useI18n } from "../i18n";
import { onNotice, setOverlayVisible, setTalking, type AppStatus, type Notice, type Settings, type TranscriptLine } from "../lib/api";
import { formatDecimal } from "../lib/format";
import { whatTheyHear } from "../lib/hear";
import { useSettings } from "../lib/useSettings";
import { useStatus } from "../lib/useStatus";
import { useTranscript } from "../lib/useTranscript";

export default function Overlay() {
  const [status, setStatus] = useStatus();
  const [settings] = useSettings();
  const [lines] = useTranscript(5);
  const [notice, setNotice] = useState<Notice | null>(null);
  useEffect(() => {
    const un = onNotice(setNotice);
    return () => {
      un.then((f) => f());
    };
  }, []);
  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(null), 1200);
    return () => clearTimeout(t);
  }, [notice]);
  if (!status || !settings) return null;
  return (
    <I18nProvider locale={resolveLocale(settings.uiLanguage, navigator.language)}>
      <OverlayView
        status={status}
        settings={settings}
        lines={lines.slice(-settings.overlay.lines)}
        notice={notice}
        onTalk={() => setTalking(!status.talking).then(setStatus).catch(console.error)}
      />
    </I18nProvider>
  );
}

const DOT: Record<AppStatus["session"]["state"], string> = { idle: "", connecting: "warn", live: "live", failed: "danger" };

/**
 * The whole overlay is one drag region. "deep" makes every descendant draggable;
 * Tauri's plain form only drags when the exact clicked element carries the attribute,
 * which made the text-covered overlay impossible to move.
 */
export function OverlayView({
  status,
  settings,
  lines,
  notice,
  onTalk,
}: {
  status: AppStatus;
  settings: Settings;
  lines: TranscriptLine[];
  notice: Notice | null;
  onTalk?: () => void;
}) {
  const { t, locale } = useI18n();
  const o = settings.overlay;
  const live = status.session.state === "live" || status.session.state === "connecting";
  const hear = whatTheyHear(status, settings.passthroughWhenIdle, settings.providers);
  const noticeText = notice && noticeLabel(notice, t);

  return (
    <div
      className={`ov size-${o.textSize}`}
      data-tauri-drag-region="deep"
      role="region"
      aria-label={t("overlay.label")}
      style={{ ["--ov-opacity" as string]: String(o.opacity) }}
    >
      {noticeText && (
        <div className="ov-notice" role="status">
          {noticeText}
        </div>
      )}
      <button type="button" className="ov-hide" aria-label={t("overlay.hide")} title={t("overlay.hide")} onClick={() => setOverlayVisible(false)}>
        <EyeOff size={14} strokeWidth={1.5} aria-hidden />
      </button>
      <div className="ov-lines" aria-live="polite">
        {lines.length === 0 ? (
          <div className="ov-empty">{live ? t("overlay.speakNow") : t("overlay.ready")}</div>
        ) : (
          lines.map((l, i) => <OverlayLine key={`${l.direction}-${l.id}`} line={l} old={i < lines.length - 1 && lines.length > 1} showOriginal={o.showOriginal} />)
        )}
      </div>
      {live && status.talkMode === "pushToTalk" && (
        <button
          type="button"
          className={`ov-talk${status.talking ? " on" : ""}`}
          aria-pressed={status.talking}
          // React on press, not on click: while talking the overlay re-renders ~10x per second,
          // and a click needs mousedown and mouseup on the same element. Keyboard still works.
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            onTalk?.();
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onTalk?.();
            }
          }}
        >
          {status.talking ? t("overlay.doneTalking") : t("overlay.talk")}
        </button>
      )}
      <div className="ov-foot">
        <span className={`ov-dot ${DOT[status.session.state]}`} aria-hidden />
        <span>{t(`sessionState.${status.session.state}`)}</span>
        <span className="num">
          {status.myLang.toUpperCase()}→{status.theirLang.toUpperCase()}
        </span>
        <span className={`ov-chip ${hear.tone}`}>{t(`overlay.chip.${hear.chip}`)}</span>
        {status.privateMode ? (
          <span className="ov-chip">{t("overlay.chip.private")}</span>
        ) : (
          status.cloudActive && <span className="ov-chip cloud">{t("overlay.chip.cloud")}</span>
        )}
        {live && <span>{t(`pace.${status.pace}`)}</span>}
        {o.showLatency && status.latency.lastMs !== null && (
          <span className="num">{t("common.seconds", { n: formatDecimal(status.latency.lastMs / 1000, locale) })}</span>
        )}
        {status.session.state === "failed" && <span className="ov-err">{t(`errors.${status.session.error.code}`)}</span>}
      </div>
    </div>
  );
}

function OverlayLine({ line, old, showOriginal }: { line: TranscriptLine; old: boolean; showOriginal: boolean }) {
  const { t } = useI18n();
  const me = line.direction === "me";
  // Me: my words small, what they hear big. Them: their words small, my language big.
  const main =
    line.status === "partial" ? line.original : line.status === "translating" ? <span className="ov-pending">···</span> : line.status === "failed" ? t("transcript.failed") : line.translated;
  const sub = line.status === "partial" ? null : line.original;
  return (
    <div className={`ov-line ${line.status}${old ? " old" : ""}`}>
      <span className="ov-who">{me ? t("overlay.me") : t("overlay.them")}</span>
      <span className="ov-text">
        {showOriginal && sub && (
          <span className="ov-sub">
            <bdi>{sub}</bdi>
          </span>
        )}
        <span className="ov-main">{main}</span>
      </span>
    </div>
  );
}

function noticeLabel(n: Notice, t: ReturnType<typeof useI18n>["t"]): string {
  switch (n.kind) {
    case "mode":
      return t("overlay.notice.mode", { v: t(`modes.${n.value as "off" | "text" | "voice"}`) });
    case "mute":
      return n.value === "on" ? t("overlay.notice.muteOn") : t("overlay.notice.muteOff");
    case "cancel":
      return t("overlay.notice.cancel");
    case "lang":
      return t("overlay.notice.lang", { v: t(`langs.${n.value as "id" | "en" | "ja"}`) });
    case "clickThrough":
      return n.value === "on" ? t("overlay.notice.clickThroughOn") : t("overlay.notice.clickThroughOff");
    case "private":
      return n.value === "on" ? t("overlay.notice.privateOn") : t("overlay.notice.privateOff");
    case "talk":
      return n.value === "on" ? t("overlay.notice.talkOn") : t("overlay.notice.talkOff");
    case "session":
      return n.value === "on" ? t("overlay.notice.sessionOn") : n.value === "off" ? t("overlay.notice.sessionOff") : t("overlay.notice.sessionFailed");
  }
}
