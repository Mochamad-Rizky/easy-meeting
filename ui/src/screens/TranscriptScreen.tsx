import { useEffect, useMemo, useRef, useState } from "react";
import { Copy, Download, Search, Trash2 } from "lucide-react";
import { Button, Confirm, Group, MenuButton, Segmented, useCopy } from "../components/ui";
import { Utterance } from "../components/Utterance";
import { useI18n } from "../i18n";
import { exportTranscript, revealExport, type ExportFormat } from "../lib/api";
import { exportStem } from "../lib/format";
import { toMarkdown, toPlainText, toSrt, type ExportLabels } from "../lib/transcript";
import type { ScreenProps } from "./types";

type Filter = "all" | "me" | "them";

export default function TranscriptScreen({ status, lines, clearLines, run, toast }: ScreenProps) {
  const { t } = useI18n();
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [confirmClear, setConfirmClear] = useState(false);
  const [exportedCount, setExportedCount] = useState(0);
  const [copied, copy] = useCopy();
  const listRef = useRef<HTMLDivElement>(null);
  const [atBottom, setAtBottom] = useState(true);
  const [unseen, setUnseen] = useState(false);

  const labels: ExportLabels = {
    me: t("session.me"),
    them: t("session.them"),
    cancelled: t("transcript.cancelled"),
    failed: t("transcript.failed"),
  };
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return lines.filter(
      (l) => (filter === "all" || l.direction === filter) && (!q || l.original.toLowerCase().includes(q) || l.translated.toLowerCase().includes(q)),
    );
  }, [lines, filter, query]);
  const startMs = status.sessionStartedMs ?? lines[0]?.atMs ?? 0;

  // Follow new lines only while the user is already at the bottom (UI spec §5.3).
  useEffect(() => {
    const el = listRef.current;
    if (!el) return;
    if (atBottom) el.scrollTop = el.scrollHeight;
    else setUnseen(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lines.length]);

  const doExport = async (ext: ExportFormat) => {
    const content = ext === "md" ? toMarkdown(lines, labels) : ext === "txt" ? toPlainText(lines, labels) : toSrt(lines, labels);
    const path = await run(() => exportTranscript(content, exportStem(new Date()), ext));
    if (path) {
      setExportedCount(lines.length);
      toast({ text: t("transcript.saved"), action: { label: t("transcript.showInFinder"), run: () => run(() => revealExport(path)) } });
    }
  };

  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.transcript")}</h1>
        <span className="spacer" />
        <MenuButton
          label={t("transcript.export")}
          icon={Download}
          disabled={lines.length === 0}
          items={[
            { label: t("transcript.exportMd"), run: () => doExport("md") },
            { label: t("transcript.exportTxt"), run: () => doExport("txt") },
            { label: t("transcript.exportSrt"), run: () => doExport("srt") },
          ]}
        />
        <Button icon={Copy} disabled={lines.length === 0} onClick={() => copy(toPlainText(lines, labels))}>
          {copied ? t("common.copied") : t("transcript.copyAll")}
        </Button>
        <Button
          variant="destructive"
          icon={Trash2}
          aria-label={t("transcript.clear")}
          title={t("transcript.clear")}
          disabled={lines.length === 0}
          onClick={() => (exportedCount === lines.length ? clearLines() : setConfirmClear(true))}
        />
      </header>

      <div className="transcript-toolbar">
        <Segmented
          label={t("transcript.filter")}
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: t("transcript.filterAll") },
            { value: "me", label: t("transcript.filterMe") },
            { value: "them", label: t("transcript.filterThem") },
          ]}
        />
        <span className="spacer" />
        <label className="row">
          <Search size={14} strokeWidth={1.5} aria-hidden />
          <input className="input" type="search" placeholder={t("transcript.search")} aria-label={t("transcript.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
      </div>

      <Group>
        <div
          className="transcript-list"
          ref={listRef}
          onScroll={(e) => {
            const el = e.currentTarget;
            const bottom = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
            setAtBottom(bottom);
            if (bottom) setUnseen(false);
          }}
        >
          {lines.length === 0 ? (
            <p className="empty">{t("transcript.empty")}</p>
          ) : shown.length === 0 ? (
            <p className="empty">{t("transcript.noMatch")}</p>
          ) : (
            shown.map((l) => <Utterance key={`${l.direction}-${l.id}`} line={l} startMs={startMs} />)
          )}
          {unseen && !atBottom && (
            <Button
              className="jump-new"
              onClick={() => {
                listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
                setUnseen(false);
              }}
            >
              {t("transcript.newLines")} ↓
            </Button>
          )}
        </div>
      </Group>

      <Confirm
        open={confirmClear}
        title={t("transcript.clearTitle")}
        body={t("transcript.clearBody")}
        confirmLabel={t("transcript.clear")}
        destructive
        onCancel={() => setConfirmClear(false)}
        onConfirm={() => {
          setConfirmClear(false);
          clearLines();
        }}
      />
    </div>
  );
}
