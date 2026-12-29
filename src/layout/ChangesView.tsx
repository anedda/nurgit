import { useRef, useState } from "react";
import type { LineAction } from "../api";
import { useT } from "../i18n/context";
import type { FileGroup, FileItem } from "../lib/groups";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { MinusIcon, PlusIcon, UndoIcon } from "../components/Icons";
import Chevron from "../components/Chevron";
import { loadClosedSections, saveClosedSections } from "../settings";
import CommitBox from "./CommitBox";
import DiffPane, { type DiffState } from "./DiffPane";
import PaneSplitter from "./PaneSplitter";
import { useCommitHeight } from "./useCommitHeight";
import { usePaneWidth } from "./usePaneWidth";

interface Props {
  groups: FileGroup[];
  /** `FileItem.key` of the selected file. */
  selectedKey: string | null;
  onSelect: (item: FileItem) => void;
  diff: DiffState;
  /** An operation is running: the buttons wait. */
  busy: boolean;
  onStage: (items: FileItem[]) => void;
  onUnstage: (items: FileItem[]) => void;
  onUnstageAll: () => void;
  /** Always asks for confirmation first (the parent does). */
  onDiscard: (item: FileItem) => void;
  onRowsAction: (action: LineAction, rows: number[], token: string) => void;
  /** Is there something staged? */
  hasStaged: boolean;
  onCommit: (message: string, amend: boolean) => Promise<boolean>;
  loadLastMessage: () => Promise<string | null>;
  loadRecentMessages: () => Promise<string[] | null>;
  /** What to show instead of the diff when the selected file is in conflict (the resolution of its blocks). */
  conflictPane?: React.ReactNode;
  /** The context menu of a file (the parent decides what it offers). */
  onFileMenu: (item: FileItem, x: number, y: number) => void;
}

interface GroupProps {
  group: FileGroup;
  open: boolean;
  onFold: () => void;
  selectedKey: string | null;
  onSelect: (item: FileItem) => void;
  busy: boolean;
  onStage: (items: FileItem[]) => void;
  onUnstage: (items: FileItem[]) => void;
  onUnstageAll: () => void;
  onDiscard: (item: FileItem) => void;
  onFileMenu: (item: FileItem, x: number, y: number) => void;
}

function Group({ group, open, onFold, selectedKey, onSelect, busy, onStage, onUnstage, onUnstageAll, onDiscard, onFileMenu }: GroupProps) {
  const t = useT();
  const title = t(`ch.${group.key}`);
  const staged = group.key === "staged";
  const conflicts = group.key === "conflicts";
  return (
    <section className="fgroup" data-group={group.key}>
      <header>
        <h3>
          {conflicts ? (
            <>
              {title} <span className="count">{group.files.length}</span>
            </>
          ) : (
            <button type="button" className="sbhead" aria-expanded={open} aria-label={t("sb.fold", { title })} onClick={onFold}>
              <span className={open ? "chev open" : "chev"}><Chevron /></span>
              <span>{title}</span> <span className="count">{group.files.length}</span>
            </button>
          )}
        </h3>
        {!conflicts && (
          <button
            type="button"
            className="actbtn"
            disabled={busy || group.files.length === 0}
            onClick={() => (staged ? onUnstageAll() : onStage(group.files))}
          >
            {staged ? <MinusIcon /> : <PlusIcon />}
            {staged ? t("ch.unstageAll") : t("ch.stageAll")}
          </button>
        )}
      </header>
      {open && group.files.length === 0 && <p className="nochanges muted">{t(`ch.empty.${group.key}`)}</p>}
      <ul hidden={!open}>
        {(open ? group.files : []).map((f) => {
          const slash = f.path.lastIndexOf("/") + 1;
          return (
            <li key={f.key} className={[f.key === selectedKey ? "sel" : "", f.letter === "D" ? "deleted" : ""].filter(Boolean).join(" ") || undefined} title={f.origPath ? `${displayPath(f.origPath)} → ${displayPath(f.path)}` : displayPath(f.path)}
              onContextMenu={(e) => {
                e.preventDefault();
                onFileMenu(f, e.clientX, e.clientY);
              }}
            >
              <button
                type="button"
                className="fileitem"
                data-key={f.key}
                onClick={() => onSelect(f)}
                onKeyDown={(e) => {
                  if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
                    e.preventDefault();
                    const r = e.currentTarget.getBoundingClientRect();
                    onFileMenu(f, r.left + 12, r.bottom);
                  }
                }}
              >
                <span className={`st st-${f.letter === "?" ? "u" : f.letter === "U" ? "C" : f.letter}`}>{f.letter}</span>
                <span className="fname">
                  <span className="dir">{displayPath(f.path.slice(0, slash))}</span>
                  {displayPath(f.path.slice(slash))}
                </span>
              </button>
              {!conflicts && (
                <span className="rowactions">
                  {!staged && (
                    <button
                      type="button"
                      className="rowbtn danger"
                      disabled={busy}
                      aria-label={`${f.untracked ? t("ch.deleteNew") : t("ch.discard")}: ${displayPath(f.path)}`}
                      title={f.untracked ? t("ch.deleteNew") : t("ch.discard")}
                      onClick={() => onDiscard(f)}
                    >
                      <UndoIcon />
                    </button>
                  )}
                  <button
                    type="button"
                    className="rowbtn stage"
                    disabled={busy}
                    aria-label={`${staged ? t("ch.unstage") : t("ch.stage")}: ${displayPath(f.path)}`}
                    title={staged ? t("ch.unstage") : t("ch.stage")}
                    onClick={() => (staged ? onUnstage([f]) : onStage([f]))}
                  >
                    {staged ? <MinusIcon /> : <PlusIcon />}
                  </button>
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** Changes: files grouped by state, the diff of the selected file and the commit box. */
export default function ChangesView({
  groups,
  selectedKey,
  onSelect,
  diff,
  busy,
  onStage,
  onUnstage,
  onUnstageAll,
  onDiscard,
  onRowsAction,
  hasStaged,
  onCommit,
  loadLastMessage,
  loadRecentMessages,
  conflictPane,
  onFileMenu,
}: Props) {
  const t = useT();
  const rootRef = useRef<HTMLDivElement>(null);
  const paneRef = useRef<HTMLDivElement>(null);
  const pane = usePaneWidth("changes", rootRef, paneRef);
  const boxRef = useRef<HTMLDivElement>(null);
  const box = useCommitHeight(paneRef, boxRef);
  const [closed, setClosed] = useState<string[]>(loadClosedSections);
  const fold = (key: string) => {
    const next = closed.includes(key) ? closed.filter((k) => k !== key) : [...closed, key];
    setClosed(next);
    saveClosedSections(next);
  };
  // The conflicts stop the commit: that list cannot be closed.
  const isOpen = (key: string) => key === "conflicts" || !closed.includes(key);
  const commitOpen = isOpen("commit");
  const selected = groups.flatMap((g) => g.files.map((f) => ({ f, staged: g.key === "staged" }))).find((x) => x.f.key === selectedKey);
  const selectedConflict = groups.some((g) => g.key === "conflicts" && g.files.some((f) => f.key === selectedKey));
  return (
    <div className="changes" ref={rootRef}>
      <div className="filepane" ref={paneRef} style={pane.width === null ? undefined : { width: pane.width }}>
        <div className="filelists" onKeyDown={(e) => moveByArrows(e, groups.filter((g) => isOpen(g.key)).flatMap((g) => g.files), (f) => f.key, selectedKey, onSelect)}>
        {groups.map((g) => (
          <Group
            key={g.key}
            group={g}
            open={isOpen(g.key)}
            onFold={() => fold(g.key)}
            selectedKey={selectedKey}
            onSelect={onSelect}
            busy={busy}
            onStage={onStage}
            onUnstage={onUnstage}
            onUnstageAll={onUnstageAll}
            onDiscard={onDiscard}
            onFileMenu={onFileMenu}
          />
        ))}
        </div>
        {commitOpen && (
          <div className="splitter" role="separator" aria-orientation="horizontal" aria-label={t("ch.commitSplitter")} title={t("ch.commitSplitterHint")} tabIndex={0} onPointerDown={box.drag} onKeyDown={box.key} onDoubleClick={box.reset}>
            <span aria-hidden />
          </div>
        )}
        <CommitBox boxRef={boxRef} height={box.height} open={commitOpen} onFold={() => fold("commit")} hasStaged={hasStaged} busy={busy} onCommit={onCommit} loadLastMessage={loadLastMessage} loadRecentMessages={loadRecentMessages} />
      </div>
      <PaneSplitter pane={pane} label={t("ch.splitter")} hint={t("ch.splitterHint")} />
      {selectedConflict && conflictPane ? conflictPane : <DiffPane state={diff} status={selected?.f.letter}
          fileAction={selected && !selectedConflict ? { staged: selected.staged, disabled: busy, onClick: () => (selected.staged ? onUnstage([selected.f]) : onStage([selected.f])) } : undefined}
          editable={!selectedConflict} busy={busy} onAction={onRowsAction} />}
    </div>
  );
}
