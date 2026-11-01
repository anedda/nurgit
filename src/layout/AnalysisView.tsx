import { useState } from "react";
import { AnalysisIcon, HealthIcon, HygieneIcon, ProcessIcon, StorageIcon } from "../components/Icons";
import { useT } from "../i18n/context";
import AnalysisHealth from "./AnalysisHealth";
import AnalysisHygiene from "./AnalysisHygiene";
import AnalysisOverview from "./AnalysisOverview";
import AnalysisProcess from "./AnalysisProcess";
import AnalysisSize from "./AnalysisSize";

interface Props {
  repo: string;
  /** The local branches, for the filter. */
  branches: string[];
  /** The branch that is checked out (what the pages look at to begin with); `null` when HEAD is detached. */
  current: string | null;
  /** Changes when the repository moved: the numbers are asked again (kept answers are used while nothing moved). */
  refreshKey: string;
  /** A month of the chart was chosen (`2026-09`): the history is shown for it. */
  onMonth: (month: string) => void;
  /** A commit was chosen (from a file of the size page): the history shows it. */
  onCommit: (oid: string) => void;
  /** The history of a file was asked for. */
  onFile: (path: string) => void;
}

/** The pages of the analysis, in the bar over them. The pages of the analysis. */
const PAGES = ["overview", "health", "size", "process", "hygiene"] as const;
type Page = (typeof PAGES)[number];

/** The analysis of the repository: a bar of the same make as the toolbar chooses the page, and the page scrolls under it. */
export default function AnalysisView({ repo, branches, current, refreshKey, onMonth, onCommit, onFile }: Props) {
  const t = useT();
  const [page, setPage] = useState<Page>("overview");
  return (
    <>
      <div className="toolbar analysisbar">
        <div className="toolgroup" role="tablist" aria-label={t("analysis.pages")}>
          {PAGES.map((p) => (
            <button key={p} type="button" role="tab" aria-selected={p === page} className={p === page ? "tool on" : "tool"} onClick={() => setPage(p)}>
              {p === "overview" ? <AnalysisIcon size={16} /> : p === "health" ? <HealthIcon size={16} /> : p === "size" ? <StorageIcon size={16} /> : p === "process" ? <ProcessIcon size={16} /> : <HygieneIcon size={16} />}
              <span>{t(`analysis.page.${p}`)}</span>
            </button>
          ))}
        </div>
      </div>
      <div className="analysis" role="region" aria-label={t("analysis.title")}>
        {page === "overview" && <AnalysisOverview repo={repo} branches={branches} current={current} refreshKey={refreshKey} onMonth={onMonth} />}
        {page === "health" && <AnalysisHealth repo={repo} branches={branches} current={current} refreshKey={refreshKey} onCommit={onCommit} onFile={onFile} />}
        {page === "hygiene" && <AnalysisHygiene repo={repo} refreshKey={refreshKey} />}
        {page === "process" && <AnalysisProcess repo={repo} branches={branches} current={current} refreshKey={refreshKey} />}
        {page === "size" && <AnalysisSize repo={repo} refreshKey={refreshKey} onCommit={onCommit} />}
      </div>
    </>
  );
}
