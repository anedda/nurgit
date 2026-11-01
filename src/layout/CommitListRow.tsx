import { CopyIcon } from "../components/Icons";
import { type CommitRow } from "../api";
import { useT } from "../i18n/context";
import { ROW } from "../lib/graph";
import { authorHue, initials } from "../lib/authors";
import CommitGraph from "./CommitGraph";
import RefChips from "./RefChips";

interface Props {
  row: CommitRow;
  /** Its place in the list: the row is drawn at this height. */
  index: number;
  /** The width of the column of the graph, the same for every row. */
  graphWidth: number;
  /** The row is the selected one, one of the others of a comparison or a range, or none of them. */
  mark: "selected" | "other" | "none";
  /** The avatar of the author shows only when the history has more than one author. */
  avatars: boolean;
  date: Intl.DateTimeFormat;
  /** The id that was just copied, to show the tick. */
  copied: string | null;
  onCopy: (oid: string) => void;
  onClick: (e: React.MouseEvent) => void;
  onContextMenu: (e: React.MouseEvent) => void;
}

/** One line of the list of commits: the graph, the message with its labels, the author, the date and the id. */
export default function CommitListRow({ row, index: i, graphWidth: gw, mark, avatars, date, copied, onCopy, onClick, onContextMenu }: Props) {
  const t = useT();
  return (
    <div
      className={mark === "selected" ? "crow sel" : mark === "other" ? "crow sel other" : "crow"}
      role="row"
      aria-selected={mark !== "none"}
      aria-label={t("hist.rowLabel", { oid: row.oid.slice(0, 7), subject: row.subject })}
      style={{ top: i * ROW, height: ROW }}
      // Shift+click would select the text between the two rows.
      onMouseDown={(e) => e.shiftKey && e.preventDefault()}
      onClick={onClick}
      onContextMenu={onContextMenu}
    >
      <CommitGraph row={row} width={gw} />
      <span className="cmsg">
        <RefChips refs={row.refs} />
        <span className="subject">{row.subject}</span>
      </span>
      <span className="muted cauthor" title={row.email}>
        {avatars && (
          <i className="avatar" style={{ background: `hsl(${authorHue(row.email)} 42% 38%)` }} aria-hidden>{initials(row.author)}</i>
        )}
        <span className="aname">{row.author}</span>
      </span>
      <span className="muted cdate">{date.format(new Date(row.time * 1000))}</span>
      <span className="chash">
        <code className="muted">{row.oid.slice(0, 7)}</code>
        <button
          type="button"
          className="copybtn"
          tabIndex={-1}
          title={copied === row.oid ? t("hist.copied") : t("hist.copyHash")}
          aria-label={t("hist.copyHash")}
          onClick={(e) => {
            e.stopPropagation();
            onCopy(row.oid);
          }}
        >
          {copied === row.oid ? "✓" : <CopyIcon size={12} />}
        </button>
      </span>
    </div>
  );
}
