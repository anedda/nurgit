import { useEffect, useMemo, useState } from "react";
import { commitDetail, commitFileDiff, reflog, type CommitDetail, type CommitFile, type Reflog, type ReflogEntry } from "../api";
import FileStat from "../components/FileStat";
import { ChevronDownIcon } from "../components/Icons";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { moveByArrows } from "../lib/fileKeys";
import { displayPath } from "../lib/pathText";
import { useDiffView } from "./DiffViewContext";
import DiffPane, { type DiffState } from "./DiffPane";
import Banner from "../components/Banner";

const STATUS_CLASS: Record<string, string> = { A: "A", M: "M", D: "D", R: "R", C: "R", T: "M" };

interface Props {
  repo: string;
  onClose: () => void;
  /** The menu of a commit (branch here, check out, reset…), opened at a point; the dialog closes when one of its items is chosen. */
  onMenu: (oid: string, x: number, y: number, done: () => void) => void;
}

/** Where HEAD has been, newest first: a commit that seems lost after a reset or a rebase is here. */
export default function ReflogDialog({ repo, onClose, onMenu }: Props) {
  const t = useT();
  const { ignoreSpace } = useDiffView();
  const lang = useLanguage();
  const date = useMemo(() => new Intl.DateTimeFormat(lang, { year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), [lang]);
  const [log, setLog] = useState<Reflog | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState<ReflogEntry | null>(null);
  const [detail, setDetail] = useState<CommitDetail | null>(null);
  const [file, setFile] = useState<CommitFile | null>(null);
  const [diff, setDiff] = useState<DiffState>({ kind: "none" });

  useEffect(() => {
    let stale = false;
    reflog(repo)
      .then((l) => {
        if (stale) return;
        setLog(l);
        setChosen(l.entries[0] ?? null);
      })
      .catch((e) => !stale && setError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [repo, t]);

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

  // What the chosen commit changed: its files, and the diff of the first.
  const oid = chosen?.oid ?? null;
  useEffect(() => {
    setDetail(null);
    setFile(null);
    setDiff({ kind: "none" });
    if (!oid) return;
    let stale = false;
    commitDetail(repo, oid)
      .then((d) => {
        if (stale) return;
        setDetail(d);
        setFile(d.files[0] ?? null);
      })
      .catch((e) => !stale && setDiff({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, oid, t]);

  useEffect(() => {
    if (!detail || !file) return;
    let stale = false;
    setDiff((d) => (d.kind === "ready" ? d : { kind: "loading" }));
    commitFileDiff(repo, detail.oid, file.path, file.origPath)
      .then((result) => !stale && setDiff({ kind: "ready", path: file.path, area: "unstaged", diff: result }))
      .catch((e) => !stale && setDiff({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, detail, file, ignoreSpace, t]);

  const entries = log?.entries ?? [];
  const key = (e: ReflogEntry) => String(e.index);
  return (
    <div className="modalback" role="presentation" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal filehistory reflog" role="dialog" aria-modal="true" aria-label={t("reflog.title")}>
        <h2>
          {t("reflog.title")}
          {log && <span className="muted fhcount">{t("reflog.count", { count: entries.length })}</span>}
        </h2>
        <p className="muted reflognote">{t("reflog.hint")}</p>
        {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
        {!log && !error && <p className="muted">{t("reflog.loading")}</p>}
        {log && entries.length === 0 && <p className="muted">{t("reflog.empty")}</p>}
        {log && entries.length > 0 && (
          <div className="fhbody">
            <div className="fhleft reflogleft">
              <ul className="cfiles fhlist" onKeyDown={(e) => moveByArrows(e, entries, key, chosen ? key(chosen) : null, setChosen)}>
                {entries.map((en) => (
                  <li
                    key={en.index}
                    className={chosen?.index === en.index ? "sel" : undefined}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setChosen(en);
                      onMenu(en.oid, e.clientX, e.clientY, onClose);
                    }}
                  >
                    <button type="button" className="fileitem" data-key={key(en)} onClick={() => setChosen(en)} autoFocus={en === entries[0]}>
                      <span className="fhsubject">
                        <span className="fname">{en.subject}</span>
                        <span className="fhmeta">
                          <code>HEAD@{`{${en.index}}`}</code> <code>{en.oid.slice(0, 7)}</code> · {date.format(en.time * 1000)}
                        </span>
                        <span className="muted fhmeta" title={en.action}>{en.action}</span>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
              {log.truncated && <p className="muted fhnote">{t("reflog.truncated", { count: entries.length })}</p>}
            </div>
            <div className="reflogright">
              {detail && (
                <div className="reflogfiles">
                  <ul className="cfiles">
                    {detail.files.map((f) => (
                      <li key={f.path} className={file?.path === f.path ? "sel" : undefined} title={displayPath(f.path)}>
                        <button type="button" className="fileitem" data-key={f.path} onClick={() => setFile(f)}>
                          <span className={`st st-${STATUS_CLASS[f.status] ?? "M"}`}>{f.status}</span>
                          <span className="fname">{displayPath(f.path)}</span>
                          <FileStat added={f.additions} removed={f.deletions} />
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <DiffPane state={diff} status={file?.status} sides={detail ? { before: detail.parents[0]?.slice(0, 7) ?? "—", after: detail.oid.slice(0, 7) } : undefined} />
            </div>
          </div>
        )}
        <div className="modalbtns">
          <button
            type="button"
            disabled={!chosen}
            aria-haspopup="menu"
            onClick={(e) => {
              if (!chosen) return;
              const box = e.currentTarget.getBoundingClientRect();
              onMenu(chosen.oid, box.left, box.top - 4, onClose);
            }}
          >
            {t("reflog.actions")} <ChevronDownIcon />
          </button>
          <button type="button" className="primary" onClick={onClose}>
            {t("fh.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
