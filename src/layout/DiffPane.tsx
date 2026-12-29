import { useEffect, useState } from "react";
import type { Area, Cell, Eol, FileDiff, LineAction, Row } from "../api";
import { displayPath } from "../lib/pathText";
import { useT } from "../i18n/context";
import { segments } from "../lib/segments";
import { rowLines } from "../lib/unifiedRows";
import FileStat from "../components/FileStat";
import { CONTEXT_CHOICES, type DiffView } from "../lib/settingsModel";
import { ExpandIcon, IgnoreSpaceIcon, MinusIcon, PlusIcon, SplitViewIcon, UndoIcon, UnifiedViewIcon, WrapIcon } from "../components/Icons";
import { useDiffView } from "./DiffViewContext";
import SubmoduleChange from "./SubmoduleChange";
import { useRowPicking } from "./useRowPicking";

export type DiffState =
  | { kind: "none" }
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "ready"; path: string; area: Area; diff: FileDiff };

const EOL_NAME: Record<Eol, string> = { lf: "LF", crlf: "CRLF", cr: "CR", mixed: "mixed", none: "none" };

function Text({ cell }: { cell: Cell | null }) {
  if (!cell) return <code />;
  return (
    <code>
      {segments(cell.text, cell.marks).map((s, i) =>
        s.marked ? (
          <mark key={i}>{s.text}</mark>
        ) : (
          <span key={i}>{s.text}</span>
        ),
      )}
    </code>
  );
}

interface Edit {
  selected: boolean;
  onToggle: () => void;
}

/** A number of a line. In a diff that can be staged the numbers of a changed row pick it; one of them is reached with Tab, too. */
function LineNumber({ n, edit, main }: { n: number | null | undefined; edit: Edit | null; main: boolean }) {
  const t = useT();
  if (!edit) return <span className="ln">{n ?? ""}</span>;
  if (!main) return <span className="ln" title={t("diff.pickHint")}>{n ?? ""}</span>;
  return (
    <span
      className="ln"
      role="checkbox"
      aria-checked={edit.selected}
      aria-label={t("diff.selectRow")}
      title={t("diff.pickHint")}
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key !== " ") return;
        e.preventDefault();
        edit.onToggle();
      }}
    >
      {n ?? ""}
    </span>
  );
}

function Line({ row, edit }: { row: Row; edit: Edit | null }) {
  return (
    <div className={`sl ${row.kind}${edit ? " editable" : ""}${edit?.selected ? " picked" : ""}`} role="row">
      <LineNumber n={row.left?.number} edit={edit} main={!row.right} />
      <Text cell={row.left} />
      <LineNumber n={row.right?.number} edit={edit} main={!!row.right} />
      <Text cell={row.right} />
    </div>
  );
}

/** The row as the unified view draws it: the old line and the new one (or the one line it has), one column of text. */
function UnifiedRow({ row, edit }: { row: Row; edit: Edit | null }) {
  return (
    <>
      {rowLines(row).map((l, k) => (
        <div key={k} className={`ul ${l.kind}${edit ? " editable" : ""}${edit?.selected ? " picked" : ""}`} role="row">
          <LineNumber n={l.oldNo} edit={edit} main={l.first && l.kind === "del"} />
          <LineNumber n={l.newNo} edit={edit} main={l.first && l.kind === "add"} />
          <span className="sign" aria-hidden>{l.kind === "del" ? "−" : l.kind === "add" ? "+" : ""}</span>
          <Text cell={l.cell} />
        </div>
      ))}
    </>
  );
}

/** The two ways to see a diff, side by side or in one column. */
function ViewSwitch({ view, setView }: { view: DiffView; setView: (view: DiffView) => void }) {
  const t = useT();
  return (
    <div className="viewseg" role="group" aria-label={t("diff.viewLabel")}>
      <button type="button" aria-pressed={view === "split"} onClick={() => setView("split")}>
        <SplitViewIcon />
        {t("diff.viewSplit")}
      </button>
      <button type="button" aria-pressed={view === "unified"} onClick={() => setView("unified")}>
        <UnifiedViewIcon />
        {t("diff.viewUnified")}
      </button>
    </div>
  );
}

/** What changes how a diff is read: whitespace that does not count, wrapped lines, how many lines around a change. */
function DiffOptions() {
  const t = useT();
  const { ignoreSpace, setIgnoreSpace, wrap, setWrap, context, setContext } = useDiffView();
  return (
    <div className="diffopts" role="group" aria-label={t("diff.options")}>
      <button type="button" className="icon" aria-pressed={ignoreSpace} aria-label={t("diff.ignoreSpace")} title={`${t("diff.ignoreSpace")} — ${t("diff.ignoreSpaceHint")}`} onClick={() => setIgnoreSpace(!ignoreSpace)}>
        <IgnoreSpaceIcon size={16} />
      </button>
      <button type="button" className="icon" aria-pressed={wrap} aria-label={t("diff.wrap")} title={`${t("diff.wrap")} — ${t("diff.wrapHint")}`} onClick={() => setWrap(!wrap)}>
        <WrapIcon size={16} />
      </button>
      <select value={context} aria-label={t("diff.context")} title={t("diff.context")} onChange={(e) => setContext(Number(e.target.value))}>
        {CONTEXT_CHOICES.map((c) => (
          <option key={c} value={c}>{t("diff.contextLines", { count: c })}</option>
        ))}
      </select>
    </div>
  );
}

const NO_ROWS: Row[] = [];

const STATUS_CLASS: Record<string, string> = { A: "A", M: "M", D: "D", R: "R", C: "R", T: "M", U: "C", "?": "u" };

/** The stretches of unchanged rows worth folding: where each starts, and where it ends (not included). */
function foldable(rows: Row[], context: number): Map<number, number> {
  const folds = new Map<number, number>();
  let i = 0;
  while (i < rows.length) {
    if (rows[i].kind !== "equal") {
      i++;
      continue;
    }
    let end = i;
    while (end < rows.length && rows[end].kind === "equal") end++;
    const from = i === 0 ? 0 : i + context;
    const to = end === rows.length ? end : end - context;
    // Folding one line would take as much room as showing it.
    if (to - from >= 2) folds.set(from, to);
    i = end;
  }
  return folds;
}

/** What a block of the diff does: the line where it starts, the lines it adds and removes. */
function hunkSummary(rows: Row[], start: number, end: number) {
  const first = rows[start];
  let added = 0;
  let removed = 0;
  for (const r of rows.slice(start, end)) {
    if (r.kind !== "leftOnly") added += r.right ? 1 : 0;
    if (r.kind !== "rightOnly") removed += r.left ? 1 : 0;
  }
  return { line: first.right?.number ?? first.left?.number ?? 0, added, removed };
}

/** A path with the folders dimmed and the name of the file in evidence. */
function FilePath({ path, gone = false }: { path: string; gone?: boolean }) {
  const cut = path.lastIndexOf("/") + 1;
  return (
    <span className={gone ? "fpath gone" : "fpath"}>
      <span className="dir">{path.slice(0, cut)}</span>
      <b>{path.slice(cut)}</b>
    </span>
  );
}

function Message({ text, kind = "info" }: { text: string; kind?: "info" | "error" }) {
  return <div className={`diffmsg ${kind}`}>{text}</div>;
}

/** The difference of the selected file, side by side, with the changed words marked. */
export default function DiffPane({
  state,
  editable = false,
  busy = false,
  onAction,
  status,
  sides,
  fileAction,
}: {
  /** Stage (or unstage) the whole file, from the title of its diff. */
  fileAction?: { staged: boolean; disabled?: boolean; onClick: () => void };
  state: DiffState;
  /** The letter of the file in its list (A, M, D, R): shown before its name. */
  status?: string;
  /** What the two columns are, when the default for the area is not it (two commits: their ids). */
  sides?: { before: string; after: string };
  /** Rows can be staged (or unstaged, or discarded) by block, or by selecting their text or their numbers. */
  editable?: boolean;
  /** An operation is running: the actions are there, but off (the rows do not move). */
  busy?: boolean;
  onAction?: (action: LineAction, rows: number[], token: string) => void;
}) {
  const t = useT();
  const { view: usualView, setView: setUsualView, ignoreSpace, wrap, context } = useDiffView();
  /** The view chosen by hand for a new or deleted file: it holds for that file only, and the usual one stays as it is. */
  const [oneSidedView, setOneSidedView] = useState<{ path: string; view: DiffView } | null>(null);
  // A new comparison (after any change of the file) means new row numbers: what was picked or opened is meaningless.
  const token = state.kind === "ready" && state.diff.kind === "text" ? state.diff.token : null;
  const [opened, setOpened] = useState<ReadonlySet<number>>(new Set());
  useEffect(() => {
    setOpened(new Set());
  }, [token]);
  // Rows made without the whitespace are not the ones git stages: staging by lines waits until it counts again.
  const canEdit = editable && !!onAction && !ignoreSpace;
  const { picks, body: bodyRef, toggle, onMouseDown } = useRowPicking(state.kind === "ready" && state.diff.kind === "text" ? state.diff.rows : NO_ROWS, token, canEdit);
  const picked = picks.rows;
  if (state.kind === "none") return <div className="diffpane"><Message text={t("diff.select")} /></div>;
  if (state.kind === "loading") return <div className="diffpane"><Message text={t("diff.loading")} /></div>;
  if (state.kind === "error") return <div className="diffpane"><Message text={state.message} kind="error" /></div>;

  const { path, diff, area } = state;
  const staged0 = area === "staged";
  const labels = sides ?? { before: staged0 ? t("diff.sideHead") : t("diff.sideIndex"), after: staged0 ? t("diff.sideIndex") : t("diff.sideWork") };
  let body;
  let summary = null;
  let switcher = null;
  if (diff.kind === "binary") body = <Message text={t("diff.binary")} />;
  else if (diff.kind === "submodule") body = <SubmoduleChange diff={diff} />;
  else if (diff.kind === "tooLarge") {
    body = <Message text={t("diff.tooLarge", { size: (diff.bytes / (1024 * 1024)).toFixed(1) })} />;
  } else {
    const { stats, left, right } = diff;
    const identical = stats.changed === 0 && stats.leftOnly === 0 && stats.rightOnly === 0;
    summary = <FileStat added={stats.rightOnly + stats.changed} removed={stats.leftOnly + stats.changed} />;
    // Equal rows but a change in git's eyes: only the line endings (or the file mode) differ.
    if (identical && left.eol && right.eol && left.eol !== right.eol) {
      body = <Message text={t("diff.eolOnly", { from: EOL_NAME[left.eol], to: EOL_NAME[right.eol] })} />;
    } else if (identical && diff.rows.length === 0) {
      body = <Message text={t("diff.emptyFile")} />;
    } else if (identical) {
      body = <Message text={t("diff.noTextChange")} />;
    } else {
      const staged = area === "staged";
      const act = (action: LineAction, rows: number[]) => onAction?.(action, rows, diff.token);
      const range = (a: number, b: number) => Array.from({ length: b - a }, (_, k) => a + k);
      const hunkAt = new Map(diff.hunks.map((h) => [h.start, h]));
      const folds = foldable(diff.rows, context);
      // A new file has nothing on the left and a deleted one nothing on the right: side by side would be half empty, so they start in one column.
      const oneSided = diff.rows.every((row) => !row.left) || diff.rows.every((row) => !row.right);
      const view = !oneSided ? usualView : oneSidedView?.path === path ? oneSidedView.view : "unified";
      const setView = oneSided ? (v: DiffView) => setOneSidedView({ path, view: v }) : setUsualView;
      // Rows inside a fold: not drawn when it is closed (its first row draws the bar), drawn when open.
      const hidden = new Set<number>();
      for (const [from, to] of folds) if (!opened.has(from)) for (let k = from + 1; k < to; k++) hidden.add(k);
      const chosen = [...picked].sort((a, b) => a - b);
      // The actions on the rows picked, next to them. A press on the bar must not take the selection away.
      const pickbar = (
        <div className={`pickbar${picks.above ? " above" : ""}`} role="toolbar" aria-label={t("diff.pickActions")} onMouseDown={(e) => (e.preventDefault(), e.stopPropagation())}>
          <button type="button" className="actbtn" disabled={busy} onClick={() => act(staged ? "unstage" : "stage", chosen)}>
            {staged ? <MinusIcon /> : <PlusIcon />}
            {staged ? t("diff.unstageLines", { count: chosen.length }) : t("diff.stageLines", { count: chosen.length })}
          </button>
          {!staged && (
            <button type="button" className="actbtn danger" disabled={busy} onClick={() => act("discard", chosen)}>
              <UndoIcon />
              {t("diff.discardLines")}
            </button>
          )}
        </div>
      );
      switcher = (
        <>
          <DiffOptions />
          <ViewSwitch view={view} setView={setView} />
        </>
      );
      if (editable && ignoreSpace) summary = <>{summary}<span className="muted">{t("diff.readOnlySpace")}</span></>;
      body = (
        <div ref={bodyRef} className={`diffbody${wrap ? " wrap" : ""}${canEdit ? " canpick" : ""}`} role="table" onMouseDown={onMouseDown}>
          {view === "split" && (
            <div className="sidehead" role="row">
              <span />
              <span className="side">
                {t("diff.before")} <code>{labels.before}</code>
              </span>
              <span />
              <span className="side">
                {t("diff.after")} <code>{labels.after}</code>
              </span>
            </div>
          )}
          {diff.rows.map((row, i) => {
            if (hidden.has(i)) return null;
            const fold = folds.get(i);
            if (fold !== undefined && !opened.has(i)) {
              return (
                <button key={i} type="button" className="fold" onClick={() => setOpened((o) => new Set(o).add(i))}>
                  <ExpandIcon />
                  {t("conflict.unchanged", { count: fold - i })}
                </button>
              );
            }
            const hunk = canEdit ? hunkAt.get(i) : undefined;
            const sum = hunk ? hunkSummary(diff.rows, hunk.start, hunk.end) : null;
            return (
              <div key={i} className="rowwrap" data-row={i} data-change={row.kind === "equal" ? undefined : ""}>
                {hunk && sum && (
                  <div className="hunkbar" role="group">
                    <span className="hunkinfo">
                      {t("diff.hunkLine", { line: sum.line })} <FileStat added={sum.added} removed={sum.removed} />
                    </span>
                    <button type="button" className="actbtn" disabled={busy} onClick={() => act(staged ? "unstage" : "stage", range(hunk.start, hunk.end))}>
                      {staged ? <MinusIcon /> : <PlusIcon />}
                      {staged ? t("diff.unstageHunk") : t("diff.stageHunk")}
                    </button>
                    {!staged && (
                      <button type="button" className="actbtn danger" disabled={busy} onClick={() => act("discard", range(hunk.start, hunk.end))}>
                        <UndoIcon />
                        {t("diff.discardHunk")}
                      </button>
                    )}
                  </div>
                )}
                {view === "unified" ? (
                  <UnifiedRow row={row} edit={canEdit && row.kind !== "equal" ? { selected: picked.has(i), onToggle: () => toggle(i) } : null} />
                ) : (
                  <Line row={row} edit={canEdit && row.kind !== "equal" ? { selected: picked.has(i), onToggle: () => toggle(i) } : null} />
                )}
                {canEdit && picks.at === i && pickbar}
              </div>
            );
          })}
        </div>
      );
    }
  }

  return (
    <div className="diffpane">
      <div className="difftitle">
        {status && <span className={`st st-${STATUS_CLASS[status] ?? "M"}`}>{status}</span>}
        <FilePath path={displayPath(path)} gone={status === "D"} />
        {summary}
        {fileAction && (
          <button type="button" className="actbtn fileact" disabled={fileAction.disabled} onClick={fileAction.onClick}>
            {fileAction.staged ? <MinusIcon /> : <PlusIcon />}
            {fileAction.staged ? t("diff.unstageFile") : t("diff.stageFile")}
          </button>
        )}
        {switcher}
      </div>
      {body}
    </div>
  );
}
