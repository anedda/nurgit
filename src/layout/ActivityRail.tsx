import BranchIcon from "../components/BranchIcon";
import { AnalysisIcon } from "../components/Icons";
import { useT } from "../i18n/context";
import type { SidebarMode } from "../lib/sidebarModel";

/** The column of icons at the left of a repository: it chooses what the page is, and with it which bars are shown. */
export default function ActivityRail({ mode, onMode }: { mode: SidebarMode; onMode: (mode: SidebarMode) => void }) {
  const t = useT();
  return (
    <div className="sb-strip" role="tablist" aria-orientation="vertical">
      <button type="button" role="tab" aria-selected={mode === "refs"} className={mode === "refs" ? "sb-tab on" : "sb-tab"} title={t("sidebar.refs")} aria-label={t("sidebar.refs")} onClick={() => onMode("refs")}>
        <BranchIcon size={20} />
      </button>
      <button type="button" role="tab" aria-selected={mode === "analysis"} className={mode === "analysis" ? "sb-tab on" : "sb-tab"} title={t("sidebar.analysis")} aria-label={t("sidebar.analysis")} onClick={() => onMode("analysis")}>
        <AnalysisIcon size={20} />
      </button>
    </div>
  );
}
