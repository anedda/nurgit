import { useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { CloudIcon, StashIcon, TagIcon } from "../components/Icons";
import SearchField from "../components/SearchField";
import { useT } from "../i18n/context";
import { clampSidebarWidth, type SidebarState } from "../lib/sidebarModel";
import { buildRows, type TreeRow } from "../lib/sidebarTree";

export interface SidebarEntry {
  id: string;
  /** The full name: `feature/login`. In a folder only the last part is shown. */
  label: string;
  current?: boolean;
  /** Small text at the right (ahead/behind of a branch). */
  badge?: string;
  title?: string;
}

export interface SidebarSection {
  key: string;
  title: string;
  items: string[];
  /** The item to mark as current (the branch that is checked out). */
  current?: string;
  /** Show how many items there are. */
  showCount?: boolean;
  /** Entries with more than a name; when present they are shown instead of `items`. */
  entries?: SidebarEntry[];
  /** What to say when the section has nothing in it, and the action offered next to it (`emptyLabel` is its full name). */
  emptyHint?: string;
  emptyAction?: string;
  emptyLabel?: string;
  /** Names with a `/` go into folders. */
  grouped?: boolean;
  /** Names that start with the same word and a `-` or `_` go into a folder, too (see `buildRows`). */
  groupByPrefix?: boolean;
  /** The folders of this section start open (the others start closed, unless they hold the current entry). */
  foldersOpen?: boolean;
  /** What the pointer over a first level folder shows (the address of a remote); `undefined`: nothing. */
  folderTitle?: (path: string) => string | undefined;
  /** Written on the current entry (`HEAD`). */
  currentTag?: string;
  /** A small icon before each entry that is not the current one (branches have none: the dot says it). */
  itemIcon?: "cloud" | "tag" | "stash";
}

export interface SidebarActions {
  /** A click on an entry (a single one: `onActivate` is the double click). */
  onSelect?: (section: string, id: string) => void;
  onActivate?: (section: string, id: string) => void;
  onContext?: (section: string, id: string, x: number, y: number) => void;
  /** The menu of a folder (the remotes: their name is a folder of their branches). */
  onFolderContext?: (section: string, path: string, x: number, y: number) => void;
  /** The action offered in an empty section (see `emptyAction`). */
  onEmptyAction?: (section: string) => void;
}

interface SectionProps {
  section: SidebarSection;
  actions: SidebarActions;
  filter: string;
  collapsed: boolean;
  onFold: () => void;
  /** What the user chose for a folder (by path in this section). */
  chosen: ReadonlyMap<string, boolean>;
  onChooseFolder: (path: string, open: boolean) => void;
  /** The entry clicked last, or reached with the arrow keys, in this section. */
  picked: string | null;
  onPick: (id: string) => void;
}

const Chevron = () => (
  <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d="M6 3.5L10.5 8 6 12.5" />
  </svg>
);

const FolderIcon = () => (
  <svg viewBox="0 0 20 20" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" aria-hidden>
    <path d="M2.5 5.5a1 1 0 0 1 1-1h4l1.5 2h7.5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-13a1 1 0 0 1-1-1z" />
  </svg>
);

/** What a section lists, as rows: flat, or as a tree of folders. */
function rowsOf(section: SidebarSection, filter: string, chosen: ReadonlyMap<string, boolean>): TreeRow<SidebarEntry>[] {
  const { items, current, entries, grouped = false, foldersOpen = false } = section;
  const list: SidebarEntry[] = entries ?? items.map((name) => ({ id: name, label: name, current: name === current }));
  if (grouped) return buildRows(list, { filter, chosen, openByDefault: foldersOpen, keep: (e) => !!e.current, pin: (e) => !!e.current, groupByPrefix: section.groupByPrefix });
  const needle = filter.trim().toLowerCase();
  return list.filter((e) => e.label.toLowerCase().includes(needle)).map((entry) => ({ kind: "item" as const, entry, name: entry.label, depth: 0 }));
}

/**
 * The arrow keys go to the previous or the next entry of the panel (folders and entries, whatever the section) and
 * choose it, as a click would; Home and End go to the first and the last. True if the key was one of them.
 */
function moveFocus(ev: ReactKeyboardEvent<HTMLElement>): boolean {
  if (ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey) return false;
  if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(ev.key)) return false;
  const stops = Array.from(ev.currentTarget.closest(".sb-panel")?.querySelectorAll<HTMLElement>(".sbitem, .sbfolder") ?? []);
  const at = stops.indexOf(ev.currentTarget);
  const to = ev.key === "Home" ? 0 : ev.key === "End" ? stops.length - 1 : ev.key === "ArrowDown" ? Math.min(at + 1, stops.length - 1) : Math.max(at - 1, 0);
  ev.preventDefault();
  const next = stops[to];
  if (!next || next === ev.currentTarget) return true;
  next.focus();
  // An entry is chosen as if it had been clicked; a folder is only reached (Enter or a click opens it).
  if (next.classList.contains("sbitem")) next.click();
  return true;
}

function Section({ section, actions, filter, collapsed, onFold, chosen, onChooseFolder, picked, onPick }: SectionProps) {
  const t = useT();
  const { key, title, showCount = true, currentTag, itemIcon, emptyHint, emptyAction, emptyLabel } = section;
  const rows = rowsOf(section, filter, chosen);
  const total = rows.reduce((n, r) => n + (r.kind === "item" ? 1 : 0), 0);
  // With a filter, a section with nothing in it is not shown at all.
  if (filter.trim() !== "" && total === 0) return null;
  const shown = filter.trim() !== "" || !collapsed;
  return (
    <section className="sbsec" aria-label={title}>
      <h3>
        <button type="button" className="sbhead" aria-expanded={shown} aria-label={t("sb.fold", { title })} onClick={onFold}>
          <span className={shown ? "chev open" : "chev"}><Chevron /></span>
          <span>{title}</span>
          {showCount && <span className="count">{filter.trim() !== "" ? total : (section.entries ?? section.items).length}</span>}
        </button>
      </h3>
      {shown && (
        <ul>
          {rows.length === 0 && emptyHint && filter.trim() === "" && (
            <li className="sbempty">
              <span className="muted">{emptyHint}</span>
              {emptyAction && actions.onEmptyAction && (
                <button type="button" aria-label={emptyLabel ?? emptyAction} onClick={() => actions.onEmptyAction?.(key)}>
                  {emptyAction}
                </button>
              )}
            </li>
          )}
          {rows.map((r) =>
            r.kind === "folder" ? (
              <li key={`f:${r.path}`} className="sbfolderrow">
                <button
                  type="button"
                  className="sbfolder"
                  aria-expanded={r.open}
                  title={r.depth === 0 ? section.folderTitle?.(r.path) : undefined}
                  style={{ paddingLeft: 12 + r.depth * 14 }}
                  onClick={() => onChooseFolder(r.path, !r.open)}
                  onContextMenu={(ev) => {
                    if (!actions.onFolderContext || r.depth !== 0) return;
                    ev.preventDefault();
                    actions.onFolderContext(key, r.path, ev.clientX, ev.clientY);
                  }}
                  onKeyDown={(ev) => {
                    if (moveFocus(ev)) return;
                    if (r.depth === 0 && (ev.key === "ContextMenu" || (ev.shiftKey && ev.key === "F10"))) {
                      ev.preventDefault();
                      const rect = ev.currentTarget.getBoundingClientRect();
                      actions.onFolderContext?.(key, r.path, rect.left + 12, rect.bottom);
                    }
                  }}
                >
                  <span className={r.open ? "chev open" : "chev"}><Chevron /></span>
                  <FolderIcon />
                  <span className="sblabel">{r.name}</span>
                  <span className="count">{r.count}</span>
                </button>
              </li>
            ) : (
              <li key={r.entry.id} className={[r.entry.current ? "cur" : "", picked === r.entry.id ? "sel" : ""].filter(Boolean).join(" ") || undefined} title={r.entry.title ?? r.entry.label}>
                <button
                  type="button"
                  className="sbitem"
                  aria-label={r.entry.label}
                  style={{ paddingLeft: (r.entry.current ? 12 : 20) + r.depth * 14 }}
                  aria-current={picked === r.entry.id ? "true" : undefined}
                  onClick={() => {
                    onPick(r.entry.id);
                    actions.onSelect?.(key, r.entry.id);
                  }}
                  onDoubleClick={() => actions.onActivate?.(key, r.entry.id)}
                  onContextMenu={(ev) => {
                    if (!actions.onContext) return;
                    ev.preventDefault();
                    actions.onContext(key, r.entry.id, ev.clientX, ev.clientY);
                  }}
                  onKeyDown={(ev) => {
                    if (moveFocus(ev)) return;
                    if (ev.key === "Enter") actions.onActivate?.(key, r.entry.id);
                    if (ev.key === "ContextMenu" || (ev.shiftKey && ev.key === "F10")) {
                      ev.preventDefault();
                      const rect = ev.currentTarget.getBoundingClientRect();
                      actions.onContext?.(key, r.entry.id, rect.left + 12, rect.bottom);
                    }
                  }}
                >
                  {r.entry.current && <span className="dot" aria-hidden />}
                  {!r.entry.current && itemIcon === "cloud" && <CloudIcon />}
                  {!r.entry.current && itemIcon === "tag" && <TagIcon />}
                  {!r.entry.current && itemIcon === "stash" && <StashIcon />}
                  <span className="sblabel">{r.name}</span>
                  {r.entry.badge && <span className="sbbadge">{r.entry.badge}</span>}
                  {r.entry.current && currentTag && <span className="headtag">{currentTag}</span>}
                </button>
              </li>
            ),
          )}
        </ul>
      )}
    </section>
  );
}

interface FrameProps {
  state: SidebarState;
  /** The folders opened or closed by hand (`section:path` → open), when they are kept outside; else the sidebar keeps its own. */
  folders?: ReadonlyMap<string, boolean>;
  onFolders?: (next: ReadonlyMap<string, boolean>) => void;
  /** `persist` is false while the edge is being dragged and true at the end. */
  onChange: (next: SidebarState, persist: boolean) => void;
}

/** The sidebar: the panel with the references of the repository, and an edge to drag to resize it. */
export default function Sidebar({ sections, state, onChange, folders, onFolders, ...actions }: { sections: SidebarSection[] } & FrameProps & SidebarActions) {
  const t = useT();
  const drag = useRef<{ startX: number; startWidth: number } | null>(null);
  const [filter, setFilter] = useState("");
  // The folders the user opened or closed by hand, as `section:path`.
  const [ownFolders, setOwnFolders] = useState<ReadonlyMap<string, boolean>>(new Map());
  const chosen = folders ?? ownFolders;
  // The entry picked last (section and id): one in the whole panel.
  const [picked, setPicked] = useState<{ section: string; id: string } | null>(null);
  const choose = (key: string, path: string, open: boolean) => (onFolders ?? setOwnFolders)(new Map(chosen).set(`${key}:${path}`, open));
  const chosenIn = (key: string) => new Map([...chosen].filter(([id]) => id.startsWith(`${key}:`)).map(([id, open]) => [id.slice(key.length + 1), open]));
  const fold = (key: string) => onChange({ ...state, collapsed: state.collapsed.includes(key) ? state.collapsed.filter((k) => k !== key) : [...state.collapsed, key] }, true);
  const widthAt = (e: ReactPointerEvent<HTMLDivElement>, d: { startX: number; startWidth: number }) =>
    clampSidebarWidth(d.startWidth + e.clientX - d.startX);

  return (
    <aside className="sidebar" style={{ width: state.width }} aria-label={t("sidebar.label")}>
      <div className="sb-panel">
        <div className="sbfilterrow">
          <SearchField value={filter} placeholder={t("sb.filter")} onChange={setFilter} onKeyDown={(e) => { if (e.key === "Escape") setFilter(""); }} inputClass="sbfilter" />
        </div>
        {sections.map((s) => (
          <Section
            key={s.key}
            section={s}
            actions={actions}
            filter={filter}
            collapsed={state.collapsed.includes(s.key)}
            onFold={() => fold(s.key)}
            chosen={chosenIn(s.key)}
            onChooseFolder={(path, open) => choose(s.key, path, open)}
            picked={picked?.section === s.key ? picked.id : null}
            onPick={(id) => setPicked({ section: s.key, id })}
          />
        ))}
        {filter.trim() !== "" && sections.every((s) => rowsOf(s, filter, new Map()).every((r) => r.kind !== "item")) && <p className="sbnone muted">{t("sb.noMatch")}</p>}
      </div>
      <div
        className="sb-resize"
        role="separator"
        aria-orientation="vertical"
        aria-label={t("sidebar.resize")}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture?.(e.pointerId);
          drag.current = { startX: e.clientX, startWidth: state.width };
        }}
        onPointerMove={(e) => {
          if (drag.current) onChange({ ...state, width: widthAt(e, drag.current) }, false);
        }}
        onPointerUp={(e) => {
          const d = drag.current;
          drag.current = null;
          if (d) onChange({ ...state, width: widthAt(e, d) }, true);
        }}
      />
    </aside>
  );
}
