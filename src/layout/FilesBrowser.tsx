import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { FileContent, RepoFile } from "../api";
import { ChevronDownIcon, ChevronRightIcon, ChevronUpIcon, CopyIcon, FileIcon, FolderIcon } from "../components/Icons";
import SearchField from "../components/SearchField";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { buildTree, byName, filterPaths, flattenTree, foldersWithMarks, formatBytes, windowOf } from "../lib/fileTree";
import { copyText } from "../lib/clipboard";
import { displayPath } from "../lib/pathText";
import Banner from "../components/Banner";
import { usePaneWidth } from "./usePaneWidth";

const ROW_H = 22;
/** The height of the row with the names of the columns, which stays at the top of the list. */
const HEAD_H = 24;

type SortKey = "name" | "size" | "date";

const ENCODING: Record<string, string> = { utf8: "UTF-8", utf8Bom: "UTF-8 BOM", utf16Le: "UTF-16 LE", utf16Be: "UTF-16 BE", latin1: "Latin-1" };
const EOL: Record<string, string> = { lf: "LF", crlf: "CRLF", cr: "CR", mixed: "mixed" };

/** The class of the badge of a file: the same colours as in the lists of changes. */
const markClass = (mark: string) => (mark === "?" ? "u" : mark === "U" ? "C" : mark);

type Preview = { path: string; data: FileContent } | { path: string; error: string };

/**
 * Where the files come from: the working tree, or a commit. When `source` is another one the list is read again and the
 * file that is open too (so a source made for each commit shows the same file in the next one).
 */
export interface FilesSource {
  load: () => Promise<RepoFile[]>;
  read: (path: string) => Promise<FileContent>;
}

/** What the user did in the tree: folders opened, the file chosen, the filter and the order. It can live outside the view. */
export function useBrowserState() {
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [filter, setFilter] = useState("");
  const [cursor, setCursor] = useState<string | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; backwards: boolean }>({ key: "name", backwards: false });
  const [onlyMarked, setOnlyMarked] = useState(false);
  return { open, setOpen, filter, setFilter, cursor, setCursor, sort, setSort, onlyMarked, setOnlyMarked };
}
export type BrowserState = ReturnType<typeof useBrowserState>;

interface Props {
  source: FilesSource;
  /** A letter for the files that changed (M, A, D...): the working tree's state, or what a commit changed. */
  marks: ReadonlyMap<string, string>;
  /** The date column: a commit has none for each file. */
  dates: boolean;
  /** Offers to list only the marked files. */
  canFilterMarked?: boolean;
  visible: boolean;
  onMenu: (path: string, x: number, y: number, folder: boolean, mark: string | undefined) => void;
  /** Shows the file in the file manager (only where it is on the disk). */
  onReveal?: (path: string) => Promise<void>;
  /** The state of the tree, when the caller keeps it between two sources. */
  state?: BrowserState;
}

/** The files as a tree of folders, with a mark on some, and the text of the one chosen. */
export default function FilesBrowser({ source, marks, dates, canFilterMarked, visible, onMenu, onReveal, state }: Props) {
  const t = useT();
  const lang = useLanguage();
  const date = useMemo(() => new Intl.DateTimeFormat(lang, { year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), [lang]);
  const [paths, setPaths] = useState<string[] | null>(null);
  const [info, setInfo] = useState<ReadonlyMap<string, RepoFile>>(new Map());
  const [error, setError] = useState<string | null>(null);
  const own = useBrowserState();
  const { open, setOpen, filter, setFilter, cursor, setCursor, sort, setSort, onlyMarked, setOnlyMarked } = state ?? own;
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(400);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [copied, setCopied] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const treeRef = useRef<HTMLDivElement>(null);
  const split = usePaneWidth("files", rootRef, treeRef);
  const loadedFor = useRef<unknown>(null);

  // The list is read when the view is shown, and again when the source has changed since.
  useEffect(() => {
    if (!visible) return;
    if (loadedFor.current === source && paths !== null) return;
    loadedFor.current = source;
    let stale = false;
    source
      .load()
      .then((list) => {
        if (stale) return;
        setPaths(list.map((f) => f.path));
        setInfo(new Map(list.map((f) => [f.path, f])));
        setError(null);
      })
      .catch((e) => !stale && setError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [visible, source, paths, t]);

  const pathSet = useMemo(() => new Set(paths ?? []), [paths]);
  const filtering = filter.trim() !== "";
  const shown = useMemo(() => {
    const found = filterPaths(paths ?? [], filter);
    return canFilterMarked && onlyMarked ? found.filter((p) => marks.has(p)) : found;
  }, [paths, filter, canFilterMarked, onlyMarked, marks]);
  // Size and date order the files of each folder (the folders stay by name, first); the name orders both.
  const rows = useMemo(() => {
    const sign = sort.backwards ? -1 : 1;
    const by = (path: string) => (sort.key === "size" ? info.get(path)?.size : info.get(path)?.modified) ?? -1;
    const files = sort.key === "name" ? (a: string, b: string) => sign * byName(a, b) : (a: string, b: string) => sign * (by(a) - by(b)) || byName(a, b);
    return flattenTree(buildTree(shown), { open, openAll: filtering, files, foldersBackwards: sort.key === "name" && sort.backwards });
  }, [shown, open, filtering, sort, info]);
  const dirty = useMemo(() => foldersWithMarks(marks), [marks]);

  useEffect(() => {
    const el = listRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => setViewport(el.clientHeight));
    ro.observe(el);
    setViewport(el.clientHeight);
    return () => ro.disconnect();
  }, [visible]);

  // The text of the file chosen; it is read again when the source changes (the file may have), without blanking the pane.
  const cursorIsFile = cursor !== null && pathSet.has(cursor);
  useEffect(() => {
    if (!visible || !cursor || !cursorIsFile) return;
    let stale = false;
    source
      .read(cursor)
      .then((data) => !stale && setPreview({ path: cursor, data }))
      .catch((e) => !stale && setPreview({ path: cursor, error: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [visible, source, cursor, cursorIsFile, t]);

  const toggle = (path: string) =>
    setOpen((cur) => {
      const next = new Set(cur);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  const reveal = (index: number) => {
    const el = listRef.current;
    if (!el) return;
    const top = index * ROW_H;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW_H > el.scrollTop + el.clientHeight - HEAD_H) el.scrollTop = top + ROW_H - el.clientHeight + HEAD_H;
  };
  const goTo = (index: number) => {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))];
    if (!row) return;
    setCursor(row.path);
    reveal(rows.indexOf(row));
  };

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const at = cursor === null ? -1 : rows.findIndex((r) => r.path === cursor);
    const row = at >= 0 ? rows[at] : null;
    switch (e.key) {
      case "F10":
      case "ContextMenu":
        if (row && (e.key === "ContextMenu" || e.shiftKey)) {
          const box = e.currentTarget.getBoundingClientRect();
          onMenu(row.path, box.left + 40, Math.min(box.bottom - 8, box.top + (at + 1) * ROW_H - e.currentTarget.scrollTop), row.kind === "folder", row.kind === "file" ? marks.get(row.path) : undefined);
        }
        break;
      case "ArrowDown":
        goTo(at + 1);
        break;
      case "ArrowUp":
        goTo(at < 0 ? 0 : at - 1);
        break;
      case "Home":
        goTo(0);
        break;
      case "End":
        goTo(rows.length - 1);
        break;
      case "ArrowRight":
        if (row?.kind === "folder") {
          if (!row.open && !filtering) toggle(row.path);
          else goTo(at + 1);
        }
        break;
      case "ArrowLeft":
        if (row?.kind === "folder" && row.open && !filtering) toggle(row.path);
        else if (row && row.depth > 0) {
          for (let i = at - 1; i >= 0; i--) {
            if (rows[i].kind === "folder" && rows[i].depth === row.depth - 1) {
              goTo(i);
              break;
            }
          }
        }
        break;
      case "Enter":
      case " ":
        if (row?.kind === "folder" && !filtering) toggle(row.path);
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  const { first, last } = windowOf(scrollTop, viewport, rows.length, ROW_H);

  // A click on a column sorts by it; a second click turns the order around. Size and date start with the biggest and the newest.
  const sortBy = (key: SortKey) => setSort((s) => (s.key === key ? { key, backwards: !s.backwards } : { key, backwards: key !== "name" }));
  const copyContent = async (text: string) => {
    if (!(await copyText(text))) return;
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  };
  const columns: [SortKey, string][] = [["name", t("files.colName")], ["size", t("files.colSize")], ...(dates ? [["date", t("files.colDate")] as [SortKey, string]] : [])];

  let pane;
  if (!cursorIsFile || !preview || preview.path !== cursor) {
    pane = <div className="diffmsg">{t("files.select")}</div>;
  } else if ("error" in preview) {
    pane = <div className="diffmsg error">{preview.error}</div>;
  } else {
    const d = preview.data;
    if (d.kind === "text") {
      const text = d.text.replace(/\r\n?/g, "\n");
      const body = text.endsWith("\n") ? text.slice(0, -1) : text;
      const count = text === "" ? 0 : body.split("\n").length;
      pane = (
        <>
          <div className="difftitle filetitle">
            <span className="fileicon" aria-hidden><FileIcon size={16} /></span>
            <b>{displayPath(preview.path)}</b>
            {[formatBytes(d.bytes), ENCODING[d.encoding] ?? d.encoding, EOL[d.eol], t("files.lines", { count })].filter(Boolean).map((chip) => (
              <span key={chip} className="chip">{chip}</span>
            ))}
            <span className="titleactions">
              <button type="button" className="iconbtn" title={copied ? t("hist.copied") : t("files.copyContent")} aria-label={t("files.copyContent")} onClick={() => void copyContent(d.text)}>
                {copied ? <span aria-hidden>✓</span> : <CopyIcon size={14} />}
              </button>
              {onReveal && (
                <button type="button" className="iconbtn" title={t("menu.showInFileManager")} aria-label={t("menu.showInFileManager")} onClick={() => void onReveal(preview.path).catch((e) => setError(describeError(e, t)))}>
                  <FolderIcon size={14} />
                </button>
              )}
            </span>
          </div>
          {count === 0 ? (
            <div className="diffmsg">{t("files.emptyFile")}</div>
          ) : (
            <div className="ftext">
              <pre className="fgutter" aria-hidden>{Array.from({ length: count }, (_, i) => i + 1).join("\n")}</pre>
              <pre className="fcode">{body}</pre>
            </div>
          )}
        </>
      );
    } else {
      const message =
        d.kind === "binary" ? t("files.binary", { size: formatBytes(d.bytes) })
        : d.kind === "tooLarge" ? t("files.tooLarge", { size: formatBytes(d.bytes) })
        : d.kind === "missing" ? t("files.missing")
        : t("files.notAFile");
      pane = (
        <>
          <div className="difftitle"><b>{displayPath(preview.path)}</b></div>
          <div className="diffmsg">{message}</div>
        </>
      );
    }
  }

  return (
    <div className="filesview" hidden={!visible} ref={rootRef}>
      <div className="ftree" ref={treeRef} style={split.width === null ? undefined : { width: split.width }}>
        <div className="ftreehead">
          <SearchField value={filter} placeholder={t("files.filter")} onChange={setFilter} onKeyDown={(e) => { if (e.key === "Escape") setFilter(""); }} inputClass="ffilter" />
          {paths && <span className="muted fcount">{t("files.count", { count: shown.length })}</span>}
          {canFilterMarked && marks.size > 0 && (
            <label className="fonly">
              <input type="checkbox" checked={onlyMarked} onChange={(e) => setOnlyMarked(e.target.checked)} />
              {t("files.onlyChanged")}
            </label>
          )}
        </div>
        {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
        {!paths && !error && <div className="diffmsg">{t("files.loading")}</div>}
        {paths && paths.length === 0 && <div className="diffmsg">{t("files.empty")}</div>}
        {paths && paths.length > 0 && rows.length === 0 && <div className="diffmsg">{t("files.noMatch")}</div>}
        <div
          className="flist"
          ref={listRef}
          role="tree"
          aria-label={t("tab.files")}
          tabIndex={0}
          onKeyDown={onKey}
          onScroll={(e) => setScrollTop((e.target as HTMLDivElement).scrollTop)}
        >
          <div className="fcols" role="presentation" style={{ height: HEAD_H }}>
            {columns.map(([key, label]) => (
              <button key={key} type="button" className={`fcol ${key}${sort.key === key ? " on" : ""}`} aria-label={t("files.sortBy", { column: label })} onClick={() => sortBy(key)}>
                {label}
                {sort.key === key && (sort.backwards ? <ChevronDownIcon size={12} /> : <ChevronUpIcon size={12} />)}
              </button>
            ))}
          </div>
          <div style={{ height: rows.length * ROW_H, position: "relative" }}>
            {rows.slice(first, last).map((r, k) => {
              const i = first + k;
              const mark = r.kind === "file" ? marks.get(r.path) : undefined;
              return (
                <div
                  key={r.path}
                  role="treeitem"
                  aria-level={r.depth + 1}
                  aria-expanded={r.kind === "folder" ? r.open : undefined}
                  aria-selected={cursor === r.path}
                  className={`frow${cursor === r.path ? " sel" : ""}`}
                  style={{ top: i * ROW_H, height: ROW_H, paddingLeft: 8 + r.depth * 16 }}
                  title={displayPath(r.path)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setCursor(r.path);
                    onMenu(r.path, e.clientX, e.clientY, r.kind === "folder", mark);
                  }}
                  onClick={() => {
                    setCursor(r.path);
                    if (r.kind === "folder" && !filtering) toggle(r.path);
                    listRef.current?.focus();
                  }}
                >
                  <span className={r.kind === "folder" && r.open ? "chev open" : "chev"}>{r.kind === "folder" ? <ChevronRightIcon size={12} /> : null}</span>
                  {r.kind === "folder" ? <FolderIcon /> : <FileIcon />}
                  <span className="fname">{r.name}</span>
                  {r.kind === "folder" && dirty.has(r.path) && <i className="chdot" title={t("files.hasChanges")} />}
                  {mark && <span className={`st st-${markClass(mark)}`} title={t(`files.mark.${markClass(mark)}`)}>{mark}</span>}
                  <span className="fsize">{r.kind === "file" && info.get(r.path)?.size != null ? formatBytes(info.get(r.path)!.size!) : ""}</span>
                  {dates && <span className="fdate">{r.kind === "file" && info.get(r.path)?.modified != null ? date.format(info.get(r.path)!.modified! * 1000) : ""}</span>}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <div
        className="vsplitter"
        role="separator"
        aria-orientation="vertical"
        aria-label={t("files.splitter")}
        title={t("files.splitterHint")}
        tabIndex={0}
        onPointerDown={split.drag}
        onKeyDown={split.key}
        onDoubleClick={split.reset}
      >
        <span aria-hidden />
      </div>
      <div className="fpreview">{pane}</div>
    </div>
  );
}
