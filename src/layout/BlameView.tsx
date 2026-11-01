import type { Blame } from "../api";
import { useT } from "../i18n/context";
import { authorHue } from "../lib/authors";

export type BlameState =
  | { kind: "none" }
  | { kind: "loading" }
  | { kind: "deleted" }
  | { kind: "error"; message: string }
  | { kind: "ready"; path: string; blame: Blame };

/** Who last changed each line of a file: the commit, its author and its date at the start of each run of lines. */
export default function BlameView({
  state,
  format,
  onOpenCommit,
}: {
  state: BlameState;
  /** The date of a commit, written for the language in use. */
  format: (seconds: number) => string;
  onOpenCommit: (oid: string) => void;
}) {
  const t = useT();
  if (state.kind === "none") return <div className="diffpane"><div className="diffmsg">{t("hist.blameNoFile")}</div></div>;
  if (state.kind === "loading") return <div className="diffpane"><div className="diffmsg">{t("hist.blameLoading")}</div></div>;
  if (state.kind === "deleted") return <div className="diffpane"><div className="diffmsg">{t("hist.blameDeleted")}</div></div>;
  if (state.kind === "error") return <div className="diffpane"><div className="diffmsg error">{state.message}</div></div>;

  const { blame } = state;
  return (
    <div className="diffpane blamepane">
      <div className="difftitle">
        <b>{state.path}</b>
        <span className="muted">{t("hist.blameLines", { count: blame.lines.length })}</span>
      </div>
      {blame.truncated && <div className="blamenote muted">{t("hist.blameTruncated", { count: blame.lines.length.toLocaleString() })}</div>}
      <div className="diffbody" role="table">
        {blame.lines.map((line, i) => {
          const c = blame.commits[line.commit];
          const starts = i === 0 || blame.lines[i - 1].commit !== line.commit;
          const title = `${t("hist.blameTitle", { summary: c.summary, author: c.author, date: format(c.time) })}${c.boundary ? `\n${t("hist.blameFirst")}` : ""}`;
          return (
            <div key={line.number} className={starts && i > 0 ? "bl first" : "bl"} role="row" style={{ borderLeftColor: `hsl(${authorHue(c.oid)} 45% 48%)` }}>
              <span className="binfo" title={starts ? title : undefined}>
                {starts && (
                  <>
                    <button type="button" className="plink" onClick={() => onOpenCommit(c.oid)}>{c.oid.slice(0, 7)}</button>
                    <span className="bauthor">{c.author}</span>
                    <span className="muted bdate">{format(c.time)}</span>
                  </>
                )}
              </span>
              <span className="ln">{line.number}</span>
              <code>{line.text}</code>
            </div>
          );
        })}
      </div>
    </div>
  );
}
