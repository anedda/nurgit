import { useRef } from "react";
import type { LineAction } from "../api";
import { useT } from "../i18n/context";
import type { FileGroup, FileItem } from "../lib/groups";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { MinusIcon, PlusIcon, UndoIcon } from "../components/Icons";
import CommitBox from "./CommitBox";
import DiffPane, { type DiffState } from "./DiffPane";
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
  /** What to show instead of the diff when the selected file is in conflict (the resolution of its blocks). */
  conflictPane?: React.ReactNode;
  /** The context menu of a file (the parent decides what it offers). */
  onFileMenu: (item: FileItem, x: number, y: number) => void;
}

interface GroupProps {
  group: FileGroup;
  selectedKey: string | null;
  onSelect: (item: FileItem) => void;
  busy: boolean;
  onStage: (items: FileItem[]) => void;
  onUnstage: (items: FileItem[]) => void;
  onUnstageAll: () => void;
  onDiscard: (item: FileItem) => void;
  onFileMenu: (item: FileItem, x: number, y: number) => void;
}

function Group({ group, selectedKey, onSelect, busy, onStage, onUnstage, onUnstageAll, onDiscard, onFileMenu }: GroupProps) {
  const t = useT();
  const title = t(`ch.${group.key}`);
  const staged = group.key === "staged";
  const conflicts = group.key === "conflicts";
  return (
    <section className="fgroup" data-group={group.key}>
      <header>
        <h3>
          {title} <span className="count">{group.files.length}</span>
        </h3>
        {!conflicts && (
          <button
            type="button"
            className="actbtn"
            disabled={busy}
            onClick={() => (staged ? onUnstageAll() : onStage(group.files))}
          >
            {staged ? <MinusIcon /> : <PlusIcon />}
            {staged ? t("ch.unstageAll") : t("ch.stageAll")}
          </button>
        )}
      </header>
      <ul>
        {group.files.map((f) => {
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
  conflictPane,
  onFileMenu,
}: Props) {
  const t = useT();
  const rootRef = useRef<HTMLDivElement>(null);
  const paneRef = useRef<HTMLDivElement>(null);
  const pane = usePaneWidth("changes", rootRef, paneRef);
  const selected = groups.flatMap((g) => g.files.map((f) => ({ f, staged: g.key === "staged" }))).find((x) => x.f.key === selectedKey);
  const selectedConflict = groups.some((g) => g.key === "conflicts" && g.files.some((f) => f.key === selectedKey));
  return (
    <div className="changes" ref={rootRef}>
      <div className="filepane" ref={paneRef} style={pane.width === null ? undefined : { width: pane.width }} onKeyDown={(e) => moveByArrows(e, groups.flatMap((g) => g.files), (f) => f.key, selectedKey, onSelect)}>
        {groups.length === 0 && <p className="nochanges muted">{t("ch.none")}</p>}
        {groups.map((g) => (
          <Group
            key={g.key}
            group={g}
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
        <CommitBox hasStaged={hasStaged} busy={busy} onCommit={onCommit} loadLastMessage={loadLastMessage} />
      </div>
      <div
        className="vsplitter"
        role="separator"
        aria-orientation="vertical"
        aria-label={t("ch.splitter")}
        title={t("ch.splitterHint")}
        tabIndex={0}
        onPointerDown={pane.drag}
        onKeyDown={pane.key}
        onDoubleClick={pane.reset}
      >
        <span aria-hidden />
      </div>
      {selectedConflict && conflictPane ? conflictPane : <DiffPane state={diff} status={selected?.f.letter}
          fileAction={selected && !selectedConflict ? { staged: selected.staged, disabled: busy, onClick: () => (selected.staged ? onUnstage([selected.f]) : onStage([selected.f])) } : undefined}
          editable={!selectedConflict && !busy} onAction={onRowsAction} />}
    </div>
  );
}
