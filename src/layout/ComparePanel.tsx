import { useEffect, useRef, useState } from "react";
import { compareCommits, compareFileDiff, type CommitFile, type Comparison } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import FileStat, { totalOf } from "../components/FileStat";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { useDiffView } from "./DiffViewContext";
import DiffPane, { type DiffState } from "./DiffPane";
import Banner from "../components/Banner";
import PaneSplitter from "./PaneSplitter";
import { usePaneWidth } from "./usePaneWidth";

const STATUS_CLASS: Record<string, string> = { A: "A", M: "M", D: "D", R: "R", C: "R", T: "M" };

export interface Picked {
  oid: string;
  subject: string;
}

/** Two commits compared with each other: the files that differ and the diff of the chosen one. The older commit is the start. */
export default function ComparePanel({ repo, a, b, onClose }: { repo: string; a: Picked; b: Picked; onClose: () => void }) {
  const t = useT();
  /** The list of files has the same width in the Changes and Blame tabs and in the comparison of two commits. */
  const bodyRef = useRef<HTMLDivElement>(null);
  const filesRef = useRef<HTMLDivElement>(null);
  const pane = usePaneWidth("detail", bodyRef, filesRef);
  const { ignoreSpace } = useDiffView();
  const [result, setResult] = useState<Comparison | null>(null);
  const [file, setFile] = useState<CommitFile | null>(null);
  const [diff, setDiff] = useState<DiffState>({ kind: "none" });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    setResult(null);
    setFile(null);
    setError(null);
    compareCommits(repo, a.oid, b.oid)
      .then((c) => {
        if (stale) return;
        setResult(c);
        setFile(c.files[0] ?? null);
      })
      .catch((e) => !stale && setError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [repo, a.oid, b.oid, t]);

  useEffect(() => {
    if (!result || !file) {
      setDiff({ kind: "none" });
      return;
    }
    let stale = false;
    setDiff((d) => (d.kind === "ready" ? d : { kind: "loading" }));
    compareFileDiff(repo, result.from, result.to, file.path, file.origPath)
      .then((diff) => !stale && setDiff({ kind: "ready", path: file.path, area: "unstaged", diff }))
      .catch((e) => !stale && setDiff({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, result, file, ignoreSpace, t]);

  const subjectOf = (oid: string) => (oid === a.oid ? a.subject : oid === b.oid ? b.subject : "");
  const short = (oid: string) => oid.slice(0, 7);

  return (
    <div className="dpanel comparepanel">
      <header className="dhead">
        <h3>
          {t("cmp.title")}: <code>{short(result?.from ?? a.oid)}</code> → <code>{short(result?.to ?? b.oid)}</code>
        </h3>
        <div className="dsub">
          {result && (
            <>
              <span title={subjectOf(result.from)}>
                {t("cmp.from")}: <b>{subjectOf(result.from)}</b>
              </span>
              <span className="sep" aria-hidden>
                ·
              </span>
              <span title={subjectOf(result.to)}>
                {t("cmp.to")}: <b>{subjectOf(result.to)}</b>
              </span>
            </>
          )}
          <span className="grow" />
          <button type="button" className="plink" onClick={onClose}>
            {t("cmp.close")}
          </button>
        </div>
      </header>
      {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
      <div className="dbody" ref={bodyRef}>
        <div className="dleft" ref={filesRef} style={pane.width === null ? undefined : { width: pane.width }}>
          <p className="muted nfiles">{!result ? t("hist.loading") : result.files.length === 0 ? t("cmp.same") : t("hist.files", { count: result.files.length })}
            {result && result.files.length > 0 && <FileStat added={totalOf(result.files).added} removed={totalOf(result.files).removed} />}
          </p>
          <ul className="cfiles" onKeyDown={(e) => result && moveByArrows(e, result.files, (f) => f.path, file?.path ?? null, setFile)}>
            {result?.files.map((f) => (
              <li key={f.path} className={file?.path === f.path ? "sel" : undefined} title={f.origPath ? `${displayPath(f.origPath)} → ${displayPath(f.path)}` : displayPath(f.path)}>
                <button type="button" className="fileitem" data-key={f.path} onClick={() => setFile(f)}>
                  <span className={`st st-${STATUS_CLASS[f.status] ?? "M"}`}>{f.status}</span>
                  <span className="fname">{displayPath(f.path)}</span>
                  <FileStat added={f.additions} removed={f.deletions} />
                </button>
              </li>
            ))}
          </ul>
        </div>
        <PaneSplitter pane={pane} label={t("ch.splitter")} hint={t("ch.splitterHint")} />
        <DiffPane state={diff} status={file?.status} sides={result ? { before: short(result.from), after: short(result.to) } : undefined} />
      </div>
    </div>
  );
}
