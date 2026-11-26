import { Copy } from "lucide-react";
import { useI18n } from "../i18n";
import type { TranscriptLine } from "../lib/api";
import { formatClock } from "../lib/format";
import { Button, useCopy } from "./ui";

/** One utterance: who and when on the left, original and translation on the right. */
export function Utterance({ line, startMs }: { line: TranscriptLine; startMs: number }) {
  const { t } = useI18n();
  const [copied, copy] = useCopy();
  const who = line.direction === "me" ? t("session.me") : t("session.them");
  const translation =
    line.status === "translating" ? (
      <span className="utt-tag">{t("transcript.translating")}</span>
    ) : line.status === "failed" ? (
      <span className="utt-tag">{t("transcript.failed")}</span>
    ) : line.status === "partial" ? null : (
      <span className="utt-translated">{line.translated}</span>
    );
  return (
    <div className={`utt ${line.status}`}>
      <div className="utt-meta">
        <span>{who}</span>
        <span className="num">{formatClock(line.atMs - startMs)}</span>
      </div>
      <div className="utt-text">
        <span className="utt-original">{line.original}</span>
        {translation}
        {line.status === "cancelled" && <span className="utt-tag">{t("transcript.cancelled")}</span>}
      </div>
      {line.translated && line.status !== "partial" ? (
        <Button
          variant="plain"
          className="utt-copy"
          icon={Copy}
          aria-label={copied ? t("common.copied") : `${t("common.copy")}: ${line.translated}`}
          title={copied ? t("common.copied") : t("common.copy")}
          onClick={() => copy(line.translated)}
        />
      ) : (
        <span />
      )}
    </div>
  );
}
