import { SettingsIcon } from "../components/Icons";
import { useT } from "../i18n/context";
import { useTabDrag } from "./useTabDrag";

export interface TabInfo {
  /** Shown in the tab. */
  name: string;
  /** The full path, in the tooltip (two repositories can have the same name). */
  path: string;
}

interface Props {
  tabs: TabInfo[];
  /** The tab in front; `null` when the start page is. */
  active: number | null;
  onSelect: (index: number) => void;
  onClose: (index: number) => void;
  /** A tab dragged to a new place: `slot` is its position among the others. */
  onMove?: (index: number, slot: number) => void;
  onOpenRepo: () => void;
  /** The start page (clone, new repository, recent ones) is a tab of its own, always the first and never closed. */
  onHome: () => void;
  onSettings?: () => void;
  /** The button that opens and closes the sidebar, at the left; without it (the start page) the button is there but disabled. */
  sidebarOpen?: boolean;
  onToggleSidebar?: () => void;
}

/** One tab per open repository, with the buttons to open another, go to the start page and the settings. */
export default function TabBar({ tabs, active, onSelect, onClose, onMove, onOpenRepo, onHome, onSettings, sidebarOpen, onToggleSidebar }: Props) {
  const t = useT();
  const { barRef, drag, suppressClick, onTabPointerDown, registerTab } = useTabDrag({ count: tabs.length, onActivate: onSelect, onMove: onMove ?? (() => {}) });
  return (
    <div className="repotabs" role="tablist" ref={barRef}>
      <button
        type="button"
        className="repotab add sbtoggle"
        aria-pressed={onToggleSidebar ? sidebarOpen : undefined}
        aria-label={t("sidebar.toggle")}
        title={onToggleSidebar ? t("sidebar.toggle") : t("sidebar.toggleNone")}
        disabled={!onToggleSidebar}
        onClick={onToggleSidebar}
      >
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" aria-hidden>
          <rect x="2.5" y="3.5" width="15" height="13" rx="1.5" />
          <path d="M7.5 3.5v13" />
        </svg>
      </button>
      <div
        role="tab"
        tabIndex={0}
        aria-selected={active === null}
        title={t("tb.home")}
        className={`repotab hometab${active === null ? " active" : ""}`}
        onClick={onHome}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onHome();
          }
        }}
      >
        {t("tab.home")}
      </div>
      {tabs.map((tab, i) => (
        <div
          key={`${i}:${tab.path}`}
          ref={registerTab(i)}
          role="tab"
          tabIndex={0}
          aria-selected={i === active}
          title={tab.path}
          className={`repotab${i === active ? " active" : ""}${drag?.index === i ? " dragging" : ""}`}
          style={drag?.index === i ? { transform: `translateX(${drag.dx}px)` } : undefined}
          onPointerDown={onMove ? (e) => onTabPointerDown(e, i) : undefined}
          onClick={() => {
            if (!suppressClick.current) onSelect(i);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onSelect(i);
            }
          }}
        >
          {tab.name}
          <button
            type="button"
            className="x"
            aria-label={t("tab.close", { name: tab.name })}
            title={t("tab.close", { name: tab.name })}
            onClick={(e) => {
              e.stopPropagation();
              onClose(i);
            }}
          />
        </div>
      ))}
      {drag && <div className="tabmark" style={{ left: drag.mark }} aria-hidden />}
      <button type="button" className="repotab add" aria-label={t("tb.openRepo")} title={t("tb.openRepo")} onClick={onOpenRepo}>+</button>
      <span className="grow" />
      {onSettings && <button type="button" className="repotab add" aria-label={t("tb.settings")} title={t("tb.settings")} onClick={onSettings}>
        <SettingsIcon size={15} />
      </button>}
    </div>
  );
}
