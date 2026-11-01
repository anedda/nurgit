import { useT } from "../i18n/context";

/** The lines a file gained and lost: `+118 −0`. Nothing for a file that is not text. */
export default function FileStat({ added, removed }: { added: number | null; removed: number | null }) {
  const t = useT();
  if (added === null || removed === null) return null;
  return (
    <span className="fstat" title={`${t("diff.linesAdded", { count: added })}, ${t("diff.linesRemoved", { count: removed })}`}>
      <span className="add">+{added}</span>
      <span className="del">−{removed}</span>
    </span>
  );
}

/** The sum of the files of a list; binary files add nothing. */
export function totalOf(files: { additions: number | null; deletions: number | null }[]) {
  return files.reduce((sum, f) => ({ added: sum.added + (f.additions ?? 0), removed: sum.removed + (f.deletions ?? 0) }), { added: 0, removed: 0 });
}
