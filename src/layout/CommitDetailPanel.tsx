import { useRef } from "react";
import { BlameIcon, ChangesIcon, CommitIcon, CopyIcon, FolderIcon } from "../components/Icons";
import FileStat, { totalOf } from "../components/FileStat";
import { type CommitDetail, type CommitFile, type RefLabel } from "../api";
import { useT } from "../i18n/context";
import { authorHue, initials } from "../lib/authors";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { shortcut } from "../lib/shortcuts";
import BlameView, { type BlameState } from "./BlameView";
import CommitFiles from "./CommitFiles";
import DiffPane, { type DiffState } from "./DiffPane";
import { type BrowserState } from "./FilesBrowser";
import PaneSplitter from "./PaneSplitter";
import { RefList } from "./RefChips";
import { type ContainingState } from "./useCommitContaining";
import { usePaneWidth } from "./usePaneWidth";

export type DetailTab = "changes" | "commit" | "blame" | "files";

const STATUS_CLASS: Record<string, string> = { A: "A", M: "M", D: "D", R: "R", C: "R", T: "M" };

interface Props {
  repo: string;
  detail: CommitDetail;
  date: Intl.DateTimeFormat;
  tab: DetailTab;
  onTab: (tab: DetailTab) => void;
  /** The id that was just copied, to show the tick. */
  copied: string | null;
  onCopy: (oid: string) => void;
  /** The message of this commit was just copied. */
  messageCopied: boolean;
  /** Copies the whole message: the first line and the body. */
  onCopyMessage: () => void;
  /** Goes to a commit of the list (a parent). */
  onGoTo: (oid: string) => void;
  /** The file of the commit whose diff (or blame) is shown. */
  file: CommitFile | null;
  onFile: (file: CommitFile) => void;
  onFileMenu?: (path: string, oid: string, x: number, y: number, deleted: boolean) => void;
  diff: DiffState;
  blameState: BlameState;
  /** The branches and tags that have this commit, for the Commit tab. */
  containing: ContainingState;
  /** The tree of the Files tab as the user left it: it stays when another commit is chosen. */
  filesState: BrowserState;
  /** The menu of a file or a folder of the tree of the commit. */
  onTreeMenu?: (path: string, oid: string, x: number, y: number, folder: boolean) => void;
}

/** What a commit is: its head (message, author, parents), the tabs, and the Commit, Changes or Blame body. */
export default function CommitDetailPanel({ repo, detail, date, tab: dtab, onTab, copied, onCopy, messageCopied, onCopyMessage, onGoTo, file, onFile, onFileMenu, diff, blameState, containing, filesState, onTreeMenu }: Props) {
  const t = useT();
  /** The list of files has the same width in the Changes and Blame tabs and in the comparison of two commits. */
  const bodyRef = useRef<HTMLDivElement>(null);
  const filesRef = useRef<HTMLDivElement>(null);
  const pane = usePaneWidth("detail", bodyRef, filesRef);
  /** The files of the commit: the same column in the Changes tab and in the Blame tab. */
  const filesColumn = (
    <div className="dleft" ref={filesRef} style={pane.width === null ? undefined : { width: pane.width }}>
      <p className="muted nfiles">
        {detail.files.length === 0 ? t("hist.noFiles") : t("hist.files", { count: detail.files.length })}
        {detail.files.length > 0 && <FileStat added={totalOf(detail.files).added} removed={totalOf(detail.files).removed} />}
      </p>
      {detail.parents.length > 1 && <p className="muted nfiles">{t("hist.mergeNote")}</p>}
      <ul className="cfiles" onKeyDown={(e) => moveByArrows(e, detail.files, (f) => f.path, file?.path ?? null, onFile)}>
        {detail.files.map((f) => (
          <li key={f.path} className={file?.path === f.path ? "sel" : undefined} title={f.origPath ? `${displayPath(f.origPath)} → ${displayPath(f.path)}` : displayPath(f.path)}
            onContextMenu={(e) => {
              if (!onFileMenu) return;
              e.preventDefault();
              onFileMenu(f.path, detail.oid, e.clientX, e.clientY, f.status === "D");
            }}
          >
            <button
              type="button"
              className="fileitem"
              data-key={f.path}
              onClick={() => onFile(f)}
              onKeyDown={(e) => {
                if (onFileMenu && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
                  e.preventDefault();
                  const r = e.currentTarget.getBoundingClientRect();
                  onFileMenu(f.path, detail.oid, r.left + 12, r.bottom, f.status === "D");
                }
              }}
            >
              <span className={`st st-${STATUS_CLASS[f.status] ?? "M"}`}>{f.status}</span>
              <span className="fname">{displayPath(f.path)}</span>
              <FileStat added={f.additions} removed={f.deletions} />
            </button>
          </li>
        ))}
      </ul>
    </div>
  );

  /** Where the commit is contained: the branches (the one checked out marked), the remote ones and the tags. */
  const containers = (state: ContainingState) => {
    if (state.kind === "loading") return <span className="muted">…</span>;
    if (state.kind !== "ready") return <span className="muted">—</span>;
    const { found } = state;
    const labels: RefLabel[] = [
      ...found.branches.map((name) => ({ name, kind: "branch" as const, current: name === found.current })),
      ...found.remotes.map((name) => ({ name, kind: "remote" as const, current: false })),
      ...found.tags.map((name) => ({ name, kind: "tag" as const, current: false })),
    ];
    if (labels.length === 0) return <span className="muted">{t("hist.containedNone")}</span>;
    return (
      <>
        <RefList refs={labels} />
        {found.more > 0 && <span className="muted">{t("hist.containedMore", { count: found.more })}</span>}
      </>
    );
  };

  return (
    <div className="dpanel">
      <header className="dhead">
        <div className="dtop">
          <h3 title={detail.message.split("\n")[0]}>{detail.message.split("\n")[0]}</h3>
          <button type="button" className="copyhash copymessage" title={t("hist.copyMessage")} onClick={onCopyMessage}>
            {messageCopied ? <span aria-hidden>✓</span> : <CopyIcon size={14} />}
            {messageCopied ? t("hist.messageCopied") : t("menu.copyMessage")}
          </button>
          <button type="button" className="copyhash" title={t("hist.copyHash")} onClick={() => onCopy(detail.oid)}>
            {copied === detail.oid ? <span aria-hidden>✓</span> : <CopyIcon size={14} />}
            {copied === detail.oid ? t("hist.copied") : t("hist.copyHashButton")}
          </button>
        </div>
        <div className="dsub">
          <i className="avatar" style={{ background: `hsl(${authorHue(detail.author.email)} 42% 38%)` }} aria-hidden>{initials(detail.author.name)}</i>
          <b>{detail.author.name}</b>
          <span>{date.format(new Date(detail.author.time * 1000))}</span>
          <span className="sep" aria-hidden>·</span>
          <code className="hashchip">{detail.oid.slice(0, 7)}</code>
          {detail.parents.length > 0 && (
            <>
              <span className="sep" aria-hidden>·</span>
              <span>{t("hist.parentsInline", { count: detail.parents.length })}</span>
              {detail.parents.map((p) => (
                <button key={p} type="button" className="plink" title={t("hist.goTo")} onClick={() => onGoTo(p)}>{p.slice(0, 7)}</button>
              ))}
            </>
          )}
        </div>
      </header>
      <div className="viewtabs dtabs" role="tablist" aria-label={t("hist.detailTabs")}>
        <button type="button" role="tab" aria-selected={dtab === "commit"} className={dtab === "commit" ? "active" : undefined} onClick={() => onTab("commit")}>
          <CommitIcon />
          {t("hist.tabCommit")}
        </button>
        <button type="button" role="tab" aria-selected={dtab === "changes"} className={dtab === "changes" ? "active" : undefined} onClick={() => onTab("changes")}>
          <ChangesIcon />
          {t("tab.changes")} <span className="count">{detail.files.length}</span>
        </button>
        <button type="button" role="tab" aria-selected={dtab === "blame"} className={dtab === "blame" ? "active" : undefined} onClick={() => onTab("blame")}>
          <BlameIcon />
          {t("hist.tabBlame")}
        </button>
        <button type="button" role="tab" aria-selected={dtab === "files"} className={dtab === "files" ? "active" : undefined} onClick={() => onTab("files")}>
          <FolderIcon />
          {t("hist.tabFiles")}
        </button>
        <span className="grow" />
        <span className="tabhint keys" title={t("hist.tabKeys")}>
          {["1", "2", "3", "4"].map((k) => (
            <kbd key={k}>{shortcut(k).replace("+", " ")}</kbd>
          ))}
        </span>
      </div>
      {dtab === "changes" ? (
        <div className="dbody" ref={bodyRef}>
          {filesColumn}
          <PaneSplitter pane={pane} label={t("ch.splitter")} hint={t("ch.splitterHint")} />
          <DiffPane state={diff} status={file?.status} sides={{ before: detail.parents[0]?.slice(0, 7) ?? "—", after: detail.oid.slice(0, 7) }} />
        </div>
      ) : dtab === "files" ? (
        <CommitFiles repo={repo} oid={detail.oid} files={detail.files} visible state={filesState} onMenu={(path, oid, x, y, folder) => onTreeMenu?.(path, oid, x, y, folder)} />
      ) : dtab === "blame" ? (
        <div className="dbody" ref={bodyRef}>
          {filesColumn}
          <PaneSplitter pane={pane} label={t("ch.splitter")} hint={t("ch.splitterHint")} />
          <BlameView state={blameState} format={(seconds) => date.format(new Date(seconds * 1000))} onOpenCommit={(oid) => onGoTo(oid)} />
        </div>
      ) : (
        <dl className="dcommit">
          <dt>{t("hist.message")}</dt>
          <dd>
            <b>{detail.message.split("\n")[0]}</b>
            {detail.message.includes("\n") && <pre className="body">{detail.message.split("\n").slice(1).join("\n").trim()}</pre>}
          </dd>
          <dt>{t("hist.author")}</dt>
          <dd className="person">
            <i className="avatar" style={{ background: `hsl(${authorHue(detail.author.email)} 42% 38%)` }} aria-hidden>{initials(detail.author.name)}</i>
            <span>{detail.author.name} <span className="muted">&lt;{detail.author.email}&gt; · {date.format(new Date(detail.author.time * 1000))}</span></span>
          </dd>
          <dt>{t("hist.committerLabel")}</dt>
          <dd className="person">
            <i className="avatar" style={{ background: `hsl(${authorHue(detail.committer.email)} 42% 38%)` }} aria-hidden>{initials(detail.committer.name)}</i>
            <span>{detail.committer.name} <span className="muted">&lt;{detail.committer.email}&gt; · {date.format(new Date(detail.committer.time * 1000))}</span></span>
          </dd>
          <dt>{t("hist.hash")}</dt>
          <dd className="person">
            <code>{detail.oid}</code>
            <button type="button" className="copybtn shown" title={copied === detail.oid ? t("hist.copied") : t("hist.copyHash")} aria-label={t("hist.copyHash")} onClick={() => onCopy(detail.oid)}>
              {copied === detail.oid ? "✓" : <CopyIcon size={12} />}
            </button>
          </dd>
          <dt>{t("hist.parents")}</dt>
          <dd>
            {detail.parents.length === 0 ? <span className="muted">—</span> : detail.parents.map((p) => (
              <button key={p} type="button" className="plink" title={t("hist.goTo")} onClick={() => onGoTo(p)}>{p.slice(0, 7)}</button>
            ))}
            {detail.parents.length > 1 && <p className="muted">{t("hist.mergeNote")}</p>}
          </dd>
          <dt>{t("hist.containedIn")}</dt>
          <dd className="containers">{containers(containing)}</dd>
        </dl>
      )}
    </div>
  );
}
