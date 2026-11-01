import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { repoFile, repoFiles, showInFileManager, type FileContent, type RepoFile, type Status } from "../api";
import { ChevronDownIcon, ChevronRightIcon, ChevronUpIcon, CopyIcon, FileIcon, FolderIcon } from "../components/Icons";
import SearchField from "../components/SearchField";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { buildTree, byName, fileMarks, filterPaths, flattenTree, foldersWithMarks, formatBytes, windowOf } from "../lib/fileTree";
import { copyText } from "../lib/clipboard";
import { displayPath } from "../lib/pathText";
import Banner from "../components/Banner";

const ROW_H = 22;
/** The height of the row with the names of the columns, which stays at the top of the list. */
const HEAD_H = 24;

type SortKey = "name" | "size" | "date";

const ENCODING: Record<string, string> = { utf8: "UTF-8", utf8Bom: "UTF-8 BOM", utf16Le: "UTF-16 LE", utf16Be: "UTF-16 BE", latin1: "Latin-1" };
const EOL: Record<string, string> = { lf: "LF", crlf: "CRLF", cr: "CR", mixed: "mixed" };

/** The class of the badge of a file: the same colours as in the lists of changes. */
const markClass = (mark: string) => (mark === "?" ? "u" : mark === "U" ? "C" : mark);

type Preview = { path: string; data: FileContent } | { path: string; error: string };

/** The files of the working tree as a tree of folders, with the state of each, and the text of the one chosen. */
export default function FilesView({ repo, status, visible, onMenu }: { repo: string; status: Status | null; visible: boolean; onMenu: (path: string, x: number, y: number, folder: boolean, mark: string | undefined) => void }) {
  const t = useT();
  const lang = useLanguage();
  const date = useMemo(() => new Intl.DateTimeFormat(lang, { year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), [lang]);
  const [paths, setPaths] = useState<string[] | null>(null);
  const [info, setInfo] = useState<ReadonlyMap<string, RepoFile>>(new Map());
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [filter, setFilter] = useState("");
  const [cursor, setCursor] = useState<string | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(400);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; backwards: boolean }>({ key: "name", backwards: false });
  const [copied, setCopied] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);
  const loadedFor = useRef<unknown>(null);

  // The list is read when the view is shown, and again when the state of the repository has changed since.
  useEffect(() => {
    if (!visible) return;
    if (loadedFor.current === status && paths !== null) return;
    loadedFor.current = status;
    let stale = false;
    repoFiles(repo)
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
  }, [visible, status, repo, paths, t]);

  const pathSet = useMemo(() => new Set(paths ?? []), [paths]);
  const filtering = filter.trim() !== "";
  const shown = useMemo(() => filterPaths(paths ?? [], filter), [paths, filter]);
  // Size and date order the files of each folder (the folders stay by name, first); the name orders both.
  const rows = useMemo(() => {
    const sign = sort.backwards ? -1 : 1;
    const by = (path: string) => (sort.key === "size" ? info.get(path)?.size : info.get(path)?.modified) ?? -1;
    const files = sort.key === "name" ? (a: string, b: string) => sign * byName(a, b) : (a: string, b: string) => sign * (by(a) - by(b)) || byName(a, b);
    return flattenTree(buildTree(shown), { open, openAll: filtering, files, foldersBackwards: sort.key === "name" && sort.backwards });
  }, [shown, open, filtering, sort, info]);
  const marks = useMemo(() => fileMarks(status?.entries ?? []), [status]);
  const dirty = useMemo(() => foldersWithMarks(marks), [marks]);

  useEffect(() => {
    const el = listRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => setViewport(el.clientHeight));
    ro.observe(el);
    setViewport(el.clientHeight);
    return () => ro.disconnect();
  }, [visible]);

  // The text of the file chosen; it is read again when the state changes (the file may have), without blanking the pane.
  const cursorIsFile = cursor !== null && pathSet.has(cursor);
  useEffect(() => {
    if (!visible || !cursor || !cursorIsFile) return;
    let stale = false;
    repoFile(repo, cursor)
      .then((data) => !stale && setPreview({ path: cursor, data }))
      .catch((e) => !stale && setPreview({ path: cursor, error: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [visible, repo, cursor, cursorIsFile, status, t]);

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
  const columns: [SortKey, string][] = [["name", t("files.colName")], ["size", t("files.colSize")], ["date", t("files.colDate")]];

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
              <button type="button" className="iconbtn" title={t("menu.showInFileManager")} aria-label={t("menu.showInFileManager")} onClick={() => void showInFileManager(repo, preview.path).catch((e) => setError(describeError(e, t)))}>
                <FolderIcon size={14} />
              </button>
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
    <div className="filesview" hidden={!visible}>
      <div className="ftree">
        <div className="ftreehead">
          <SearchField value={filter} placeholder={t("files.filter")} onChange={setFilter} onKeyDown={(e) => { if (e.key === "Escape") setFilter(""); }} inputClass="ffilter" />
          {paths && <span className="muted fcount">{t("files.count", { count: shown.length })}</span>}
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
                  <span className="fdate">{r.kind === "file" && info.get(r.path)?.modified != null ? date.format(info.get(r.path)!.modified! * 1000) : ""}</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <div className="fpreview">{pane}</div>
    </div>
  );
}
