import { type CommitRow } from "../api";
import { ROW, colorOf, laneX, nodeColor, segmentPath } from "../lib/graph";
import { isHeadRef } from "../lib/refChips";

/** The lines of a row and its node; the commit HEAD is on has a coloured node with a halo. */
export default function CommitGraph({ row, width }: { row: CommitRow; width: number }) {
  const g = row.graph;
  const head = row.refs.some(isHeadRef);
  return (
    <svg width={width} height={ROW} className="graph" aria-hidden>
      {g.segments.map((s, i) => (
        <path key={i} d={segmentPath(s, g.node)} stroke={colorOf(s.color)} strokeWidth="2" fill="none" strokeLinecap="round" />
      ))}
      {head && <circle className="headhalo" cx={laneX(g.node)} cy={ROW / 2} r={9} />}
      <circle
        className={head ? "headnode" : undefined}
        cx={laneX(g.node)}
        cy={ROW / 2}
        r={head ? 5 : row.parents.length > 1 ? 3.5 : 4.5}
        fill={head ? "var(--accent)" : row.parents.length > 1 ? nodeColor(g) : "var(--bg)"}
        stroke={head ? "var(--accent)" : nodeColor(g)}
        strokeWidth="2"
      />
    </svg>
  );
}
