import { useEffect, useMemo, useRef, useState } from "react";
import { historySearch, type CommitRow, type Scope } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { ROW, graphWidth, moveSelection } from "../lib/graph";
import { copyText } from "../lib/clipboard";
import ComparePanel from "./ComparePanel";
import CommitDetailPanel, { type DetailTab } from "./CommitDetailPanel";
import { useBrowserState } from "./FilesBrowser";
import CommitListRow from "./CommitListRow";
import { useCommitContaining } from "./useCommitContaining";
import HistoryBar, { dayStart, useSearchFields } from "./HistoryBar";
import { useCommitDetail } from "./useCommitDetail";
import { useCommitList } from "./useCommitList";
import { useListSplit } from "./useListSplit";
import Banner from "../components/Banner";

/** History: the commit list with the graph (only the rows in view are drawn), and what the selected commit changed. */
export default function HistoryView({
  repo,
  period = null,
  focus = null,
  refreshKey,
  visible,
  onCommitMenu,
  onRangeMenu,
  onFileMenu,
  onTreeMenu,
}: {
  repo: string;
  /** A month to show (`2026-09`), asked from outside (the analysis): the dates are filled in and the first commit of it is selected. */
  period?: { month: string; n: number } | null;
  /** A commit to select, asked from outside (the analysis); `n` tells a new ask from the same one again. */
  focus?: { oid: string; n: number } | null;
  refreshKey: string;
  visible: boolean;
  /** Right click (or the menu key) on a commit: where to show the menu. */
  onCommitMenu?: (row: CommitRow, x: number, y: number) => void;
  /** The menu of several commits selected with Shift+click, the newest first. */
  onRangeMenu?: (rows: CommitRow[], x: number, y: number) => void;
  /** The menu of a file of the selected commit. */
  onFileMenu?: (path: string, oid: string, x: number, y: number, deleted: boolean) => void;
  /** The menu of a file or a folder in the tree of the selected commit (the Files tab). */
  onTreeMenu?: (path: string, oid: string, x: number, y: number, folder: boolean) => void;
}) {
  const t = useT();
  const lang = useLanguage();
  const [scope, setScope] = useState<Scope>("all");
  const list = useCommitList({ repo, scope, refreshKey, visible });
  const { info, error, setError, rows, authors, listRef, viewport, range, total, selected, other, multi, selectIndex, compareWith, selectRange, multiRows, jumpTo } = list;
  const [copied, setCopied] = useState<string | null>(null);
  /** The tab of the panel below the list; it stays when another commit is chosen. */
  const [dtab, setDtab] = useState<DetailTab>("commit");
  /** The folders opened and the file chosen in the Files tab: they stay when another commit is chosen. */
  const filesState = useBrowserState();
  const rootRef = useRef<HTMLDivElement>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  // The height the user gave to the list of commits; null: half of the view.
  const split = useListSplit(rootRef, wrapRef);
  const { detail, file, setFile, diff, blameState } = useCommitDetail(repo, selected, dtab);
  const containing = useCommitContaining(repo, detail?.oid ?? null, dtab === "commit");
  const fields = useSearchFields();
  const { query, setQuery, setNoMatch, field, setField, sinceDay, setSinceDay, untilDay, setUntilDay, setSearching, canSearch, searching } = fields;

  const date = useMemo(
    () => new Intl.DateTimeFormat(lang, { year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }),
    [lang],
  );

  // Ctrl+1 to Ctrl+4 choose the tab of the panel, while the history is shown.
  useEffect(() => {
    if (!visible || !detail) return;
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
      if (e.key === "1") setDtab("commit");
      else if (e.key === "2") setDtab("changes");
      else if (e.key === "3") setDtab("blame");
      else if (e.key === "4") setDtab("files");
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [visible, detail]);

  /** Copies a text and marks for a moment what was copied: an id, or the message of a commit. */
  const copyAs = async (key: string, text: string) => {
    if (!(await copyText(text))) return;
    setCopied(key);
    window.setTimeout(() => setCopied((c) => (c === key ? null : c)), 1200);
  };
  const copyOid = (oid: string) => copyAs(oid, oid);
  const messageKey = (oid: string) => `message:${oid}`;

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape" && (other || multi)) {
      e.preventDefault();
      list.clearMarks();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c" && selected) {
      const row = rows.current.get(selected.index);
      if (row) {
        e.preventDefault();
        void copyOid(row.oid);
      }
      return;
    }
    if ((e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) && selected && onCommitMenu) {
      const row = rows.current.get(selected.index);
      const box = listRef.current?.getBoundingClientRect();
      if (row && box && multi && onRangeMenu) {
        e.preventDefault();
        onRangeMenu(multiRows(multi), box.left + 40, box.top + (selected.index + 1) * ROW - (listRef.current?.scrollTop ?? 0));
      } else if (row && box) {
        e.preventDefault();
        onCommitMenu(row, box.left + 40, box.top + (selected.index + 1) * ROW - (listRef.current?.scrollTop ?? 0));
      }
      return;
    }
    const next = moveSelection(e.key, selected?.index ?? null, total, Math.max(1, Math.floor(viewport / ROW) - 1));
    if (next === null) return;
    e.preventDefault();
    void selectIndex(next);
  };

  // A month chosen elsewhere: its first and last day go in the date fields, and the newest commit of it is selected.
  const periodSeen = useRef(0);
  useEffect(() => {
    if (!period || period.n === periodSeen.current || !visible || !info) return;
    periodSeen.current = period.n;
    const [y, m] = period.month.split("-").map(Number);
    if (!y || !m) return;
    const pad = (n: number) => String(n).padStart(2, "0");
    const first = `${y}-${pad(m)}-01`;
    const last = `${y}-${pad(m)}-${pad(new Date(y, m, 0).getDate())}`;
    setField("any");
    setQuery("");
    setSinceDay(first);
    setUntilDay(last);
    setNoMatch(false);
    historySearch(repo, scope, { query: "", field: "any", since: dayStart(first, false), until: dayStart(last, true) }, null, true)
      .then((at) => (at === null ? setNoMatch(true) : selectIndex(at)))
      .catch((e) => setError(describeError(e, t)));
    // `selectIndex` changes at every draw and is only called.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [period, visible, info, repo, scope, t]);

  // A commit asked for from outside (the analysis, a switch of branch). When the history shows only the current branch it
  // may not have the commit yet (it is read again after the switch): then it is tried once more when the history arrives.
  const focusSeen = useRef(0);
  const focusTries = useRef({ n: 0, tries: 0 });
  useEffect(() => {
    if (!focus || focus.n === focusSeen.current || !visible || !info) return;
    const tries = (focusTries.current.n === focus.n ? focusTries.current.tries : 0) + 1;
    focusTries.current = { n: focus.n, tries };
    const asked = focus.n;
    void jumpTo(focus.oid).then((found) => {
      if (found || tries >= 2) focusSeen.current = asked;
    });
    // `jumpTo` changes at every draw and is only called.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focus, visible, info]);

  const search = async (forward: boolean) => {
    if (!canSearch || searching) return;
    const filter = { query, field, since: dayStart(sinceDay, false), until: dayStart(untilDay, true) };
    setSearching(true);
    try {
      const at = await historySearch(repo, scope, filter, selected?.index ?? null, forward);
      setNoMatch(at === null);
      if (at !== null) await selectIndex(at);
    } catch (e) {
      setError(describeError(e, t));
    } finally {
      setSearching(false);
    }
  };

  const gw = graphWidth(info?.maxWidth ?? 1);
  const cols = { "--graphw": `${gw}px` } as React.CSSProperties;
  const drawn: number[] = [];
  for (let i = range.first; i < range.last; i++) drawn.push(i);


  return (
    <div className="history" hidden={!visible} ref={rootRef}>
      <HistoryBar
        scope={scope}
        onScope={setScope}
        fields={fields}
        onSearch={(forward) => void search(forward)}
        rangeCount={multi ? multi.to - multi.from + 1 : null}
        compareHint={!!selected && !other && !multi}
        total={info ? info.total : null}
      />
      {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
      <div className="commitlist" role="table" ref={wrapRef} style={split.listH === null ? cols : { ...cols, flex: "0 0 auto", height: split.listH }}>
        <div className="chead" role="row">
          {/* No visible title over the graph: the picture says it. The cell stays, for the columns and for screen readers. */}
          <span><span className="vh">{t("hist.graph")}</span></span>
          <span>{t("hist.message")}</span>
          <span>{t("hist.author")}</span>
          <span>{t("hist.date")}</span>
          <span>{t("hist.hash")}</span>
        </div>
        {!info && !error && <div className="diffmsg">{t("hist.loading")}</div>}
        {info && info.total === 0 && <div className="diffmsg">{t("hist.empty")}</div>}
        <div
          className="crows"
          ref={listRef}
          tabIndex={0}
          onKeyDown={onKey}
          onScroll={(e) => list.onScroll((e.target as HTMLDivElement).scrollTop)}
        >
          <div style={{ height: total * ROW, position: "relative" }}>
            {drawn.map((i) => {
              const row = rows.current.get(i);
              const isSel = selected?.index === i;
              const inRange = multi !== null && i >= multi.from && i <= multi.to;
              if (!row) return <div key={i} className="crow loading" style={{ top: i * ROW, height: ROW }} aria-hidden />;
              return (
                <CommitListRow
                  key={i}
                  row={row}
                  index={i}
                  graphWidth={gw}
                  mark={isSel ? "selected" : other?.index === i || inRange ? "other" : "none"}
                  avatars={authors.current.size > 1}
                  date={date}
                  copied={copied}
                  onCopy={(oid) => void copyOid(oid)}
                  onClick={(e) => void (e.shiftKey ? selectRange(i) : e.ctrlKey || e.metaKey ? compareWith(i) : selectIndex(i))}
                  onContextMenu={(e) => {
                    if (!onCommitMenu) return;
                    e.preventDefault();
                    // On one of several selected commits the menu is the one of all of them.
                    if (multi && inRange && onRangeMenu) return onRangeMenu(multiRows(multi), e.clientX, e.clientY);
                    void selectIndex(i);
                    onCommitMenu(row, e.clientX, e.clientY);
                  }}
                />
              );
            })}
          </div>
        </div>
      </div>
      <div
        className="splitter"
        role="separator"
        aria-orientation="horizontal"
        aria-label={t("hist.splitter")}
        title={t("hist.splitterHint")}
        tabIndex={0}
        onPointerDown={split.dragSplit}
        onKeyDown={split.keySplit}
        onDoubleClick={split.reset}
      >
        <span aria-hidden />
      </div>
      <div className="commitdetail">
        {other && selected && detail && other.oid !== selected.oid ? (
          <ComparePanel repo={repo} a={{ oid: selected.oid, subject: detail.message.split("\n")[0] }} b={other} onClose={list.closeComparison} />
        ) : detail ? (
          <CommitDetailPanel
            repo={repo}
            detail={detail}
            date={date}
            tab={dtab}
            onTab={setDtab}
            copied={copied}
            onCopy={(oid) => void copyOid(oid)}
            messageCopied={copied === messageKey(detail.oid)}
            onCopyMessage={() => void copyAs(messageKey(detail.oid), detail.message)}
            onGoTo={(oid) => void jumpTo(oid)}
            file={file}
            onFile={setFile}
            onFileMenu={onFileMenu}
            diff={diff}
            blameState={blameState}
            containing={containing}
            filesState={filesState}
            onTreeMenu={onTreeMenu}
          />
        ) : (
          <div className="diffmsg emptystate">
            {diff.kind === "error" ? (
              diff.message
            ) : (
              <>
                <span className="emptyicon">
                  <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden>
                    <circle cx="12" cy="12" r="3" />
                    <path d="M3 12h6M15 12h6" />
                  </svg>
                </span>
                <b>{t("hist.select")}</b>
                <span className="hint">
                  {t("hist.hintUse")} <kbd>↑</kbd> <kbd>↓</kbd> {t("hist.hintMove")}
                </span>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

