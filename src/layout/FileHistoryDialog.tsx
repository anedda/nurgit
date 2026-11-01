import { useEffect, useMemo, useState } from "react";
import { commitFileDiff, fileHistory, type FileCommit, type FileHistory } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { useDiffView } from "./DiffViewContext";
import DiffPane, { type DiffState } from "./DiffPane";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  path: string;
  onClose: () => void;
  /** Take the file back to its version at this commit (the dialog closes first). */
  onRestore: (commit: FileCommit) => void;
}

/** The commits that changed one file, newest first (renames followed), and what the chosen one did to it. */
export default function FileHistoryDialog({ repo, path, onClose, onRestore }: Props) {
  const t = useT();
  const { ignoreSpace } = useDiffView();
  const lang = useLanguage();
  const date = useMemo(() => new Intl.DateTimeFormat(lang, { year: "numeric", month: "short", day: "numeric" }), [lang]);
  const [history, setHistory] = useState<FileHistory | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState<FileCommit | null>(null);
  const [diff, setDiff] = useState<DiffState>({ kind: "none" });

  useEffect(() => {
    let stale = false;
    fileHistory(repo, path)
      .then((h) => {
        if (stale) return;
        setHistory(h);
        setChosen(h.commits[0] ?? null);
      })
      .catch((e) => !stale && setError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [repo, path, t]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  useEffect(() => {
    if (!chosen) {
      setDiff({ kind: "none" });
      return;
    }
    let stale = false;
    setDiff((d) => (d.kind === "ready" ? d : { kind: "loading" }));
    commitFileDiff(repo, chosen.oid, chosen.path, chosen.origPath)
      .then((result) => !stale && setDiff({ kind: "ready", path: chosen.path, area: "unstaged", diff: result }))
      .catch((e) => !stale && setDiff({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, chosen, ignoreSpace, t]);

  const commits = history?.commits ?? [];
  return (
    <div className="modalback" role="presentation" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal filehistory" role="dialog" aria-modal="true" aria-label={t("fh.title", { path: displayPath(path) })}>
        <h2>
          {t("fh.title", { path: displayPath(path) })}
          {history && <span className="muted fhcount">{t("fh.count", { count: commits.length })}</span>}
        </h2>
        {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
        {!history && !error && <p className="muted">{t("fh.loading")}</p>}
        {history && commits.length === 0 && <p className="muted">{t("fh.empty")}</p>}
        {history && commits.length > 0 && (
          <div className="fhbody">
            <div className="fhleft">
              <ul className="cfiles fhlist" onKeyDown={(e) => moveByArrows(e, commits, (c) => c.oid, chosen?.oid ?? null, setChosen)}>
                {commits.map((c) => (
                  <li key={c.oid} className={chosen?.oid === c.oid ? "sel" : undefined}>
                    <button type="button" className="fileitem" data-key={c.oid} onClick={() => setChosen(c)} autoFocus={c === commits[0]}>
                      <span className={`st st-${c.status === "C" ? "R" : c.status}`}>{c.status}</span>
                      <span className="fhsubject">
                        <span className="fname">{c.subject}</span>
                        <span className="muted fhmeta">
                          <code>{c.oid.slice(0, 7)}</code> · {c.author.name} · {date.format(c.author.time * 1000)}
                        </span>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
              {history.truncated && <p className="muted fhnote">{t("fh.truncated", { count: commits.length })}</p>}
            </div>
            <DiffPane state={diff} status={chosen?.status} sides={chosen ? { before: `${chosen.oid.slice(0, 7)}^`, after: chosen.oid.slice(0, 7) } : undefined} />
          </div>
        )}
        <div className="modalbtns">
          <button type="button" disabled={!chosen || chosen.status === "D"} title={chosen?.status === "D" ? t("fh.deletedThere") : undefined} onClick={() => chosen && onRestore(chosen)}>
            {t("menu.restoreVersion")}
          </button>
          <button type="button" className="primary" onClick={onClose}>
            {t("fh.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
