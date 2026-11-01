import type { RefLabel } from "../api";
import BranchIcon from "../components/BranchIcon";
import { CloudIcon, TagIcon } from "../components/Icons";
import { useT } from "../i18n/context";
import { arrangeRefs } from "../lib/refChips";

function Icon({ kind, head }: { kind: RefLabel["kind"]; head: boolean }) {
  if (head) return <BranchIcon size={11} strokeWidth={2.2} />;
  if (kind === "remote") return <CloudIcon size={11} />;
  if (kind === "tag") return <TagIcon size={11} />;
  return null;
}

/** The current branch is the only one in colour; the rest is neutral, so it does not compete with the lanes of the graph. */
function refClass(r: RefLabel): string {
  if (r.kind === "head" || (r.kind === "branch" && r.current)) return "ref ref-head";
  return `ref ref-${r.kind === "stash" || r.kind === "other" ? "branch" : r.kind}`;
}

/** Every name given, as a chip of its own (the detail of a commit lists them all, the list of commits only a few). */
export function RefList({ refs }: { refs: RefLabel[] }) {
  return (
    <>
      {refs.map((r) => (
        <span key={`${r.kind}:${r.name}`} className={refClass(r)} title={r.name}>
          <Icon kind={r.kind} head={r.kind === "branch" && r.current} />
          <span className="rname">{r.name}</span>
        </span>
      ))}
    </>
  );
}

/** The branches, remote branches and tags of a commit: a few chips, long names cut short, and "+N" for the rest. */
export default function RefChips({ refs }: { refs: RefLabel[] }) {
  const t = useT();
  const { shown, hidden } = arrangeRefs(refs);
  return (
    <>
      {shown.map((r) => (
        <span key={`${r.kind}:${r.name}`} className={refClass(r)} title={r.name}>
          <Icon kind={r.kind} head={r.kind === "head" || (r.kind === "branch" && r.current)} />
          <span className="rname">{r.name}</span>
        </span>
      ))}
      {hidden.length > 0 && (
        <span className="ref ref-more" title={hidden.map((r) => r.name).join("\n")} aria-label={t("hist.moreRefs", { names: hidden.map((r) => r.name).join(", ") })}>
          +{hidden.length}
        </span>
      )}
    </>
  );
}
