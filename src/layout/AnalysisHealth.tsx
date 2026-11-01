import { useEffect, useMemo, useRef, useState } from "react";
import { analysisHealth, type HealthReport, type Level, type Suspect } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  branches: string[];
  current: string | null;
  refreshKey: string;
  /** Show this commit in the history. */
  onCommit: (oid: string) => void;
  /** Show the history of this file. */
  onFile: (path: string) => void;
}

const PERIODS = [3, 6, 12, 24, 60, 0] as const;
const ALL = "\u0000all";

/** A path with the folders dimmed and the name in evidence; a click opens the history of the file. */
function PathButton({ path, onFile }: { path: string; onFile: (path: string) => void }) {
  const cut = path.lastIndexOf("/") + 1;
  return (
    <button type="button" className="pathlink" title={path} onClick={() => onFile(path)}>
      <span className="dir">{path.slice(0, cut)}</span>
      <b>{path.slice(cut)}</b>
    </button>
  );
}

/** The Code health page: hotspots, files that change together, who writes each folder, commits worth a look. */
export default function AnalysisHealth({ repo, branches, current, refreshKey, onCommit, onFile }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [branch, setBranch] = useState<string>(current ?? ALL);
  const [months, setMonths] = useState<number>(24);
  const [path, setPath] = useState("");
  const [pathDraft, setPathDraft] = useState("");
  const [exclude, setExclude] = useState(true);
  const [data, setData] = useState<HealthReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [again, setAgain] = useState(0);
  const fresh = useRef(false);

  const query = useMemo(() => ({ branch: branch === ALL ? null : branch, months, path: path || null, excludeGenerated: exclude }), [branch, months, path, exclude]);
  useEffect(() => {
    let stale = false;
    setLoading(true);
    analysisHealth(repo, query, fresh.current)
      .then((r) => {
        if (stale) return;
        fresh.current = false;
        setData(r);
        setError(null);
      })
      .catch((e) => !stale && setError(describeError(e, t)))
      .finally(() => !stale && setLoading(false));
    return () => {
      stale = true;
    };
  }, [repo, query, refreshKey, again, t]);

  const locale = lang === "auto" ? undefined : lang;
  const date = useMemo(() => new Intl.DateTimeFormat(locale, { year: "numeric", month: "short", day: "numeric" }), [locale]);
  const levelText = (l: Level) => t(`analysis.level.${l}`);
  const reasonText = (s: Suspect) => {
    switch (s.reason) {
      case "empty":
        return t("analysis.reasonEmpty");
      case "generic":
        return t("analysis.reasonGeneric");
      default:
        return t("analysis.reasonManyFiles", { count: s.files });
    }
  };
  const kindText = (k: "test" | "sameFolder" | "otherFolder") => t(`analysis.kind.${k}`);

  return (
    <>
      <div className="afilters">
        <label>
          <span className="muted">{t("analysis.branch")}</span>
          <select value={branch} onChange={(e) => setBranch(e.target.value)}>
            <option value={ALL}>{t("analysis.allBranches")}</option>
            {branches.map((b) => (
              <option key={b} value={b}>{b}</option>
            ))}
          </select>
        </label>
        <label>
          <span className="muted">{t("analysis.period")}</span>
          <select value={months} onChange={(e) => setMonths(Number(e.target.value))}>
            {PERIODS.map((p) => (
              <option key={p} value={p}>{p === 0 ? t("analysis.allTime") : t("analysis.lastMonths", { count: p })}</option>
            ))}
          </select>
        </label>
        <label>
          <span className="muted">{t("analysis.path")}</span>
          <input
            type="text"
            value={pathDraft}
            spellCheck={false}
            placeholder="src/, backend/"
            onChange={(e) => setPathDraft(e.target.value)}
            onBlur={() => setPath(pathDraft.trim())}
            onKeyDown={(e) => e.key === "Enter" && setPath(pathDraft.trim())}
          />
        </label>
        <label className="acheck">
          <input type="checkbox" checked={exclude} onChange={(e) => setExclude(e.target.checked)} />
          <span>{t("analysis.excludeGenerated")}</span>
        </label>
        <span className="grow" />
        <span className="muted astatus" role="status">{loading ? t("analysis.loading") : data ? t("analysis.cached") : ""}</span>
        <button
          type="button"
          className="actbtn"
          disabled={loading}
          onClick={() => {
            fresh.current = true;
            setAgain((n) => n + 1);
          }}
        >
          {t("analysis.recompute")}
        </button>
      </div>

      {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
      {data?.truncated && <div className="banner info" role="status">{t("analysis.truncated", { count: data.commits })}</div>}

      {data && (
        <div className="abody" aria-busy={loading}>
          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.hotspots")}>
              <h3>{t("analysis.hotspots")}</h3>
              <p className="muted">{t("analysis.hotspotsHint")}</p>
              {data.hotspots.length === 0 ? (
                <p className="muted">{t("analysis.noHotspots")}</p>
              ) : (
                <ul className="rowlist">
                  {data.hotspots.map((h) => (
                    <li key={h.path}>
                      <PathButton path={h.path} onFile={onFile} />
                      <span className="share wide" title={t("analysis.complexityOf", { count: h.complexity })}><i className={`lv-${h.level}`} style={{ width: `${h.score}%` }} /></span>
                      <b>{h.commits}</b>
                      <span className={`chip lv-${h.level}`}>{levelText(h.level)}</span>
                    </li>
                  ))}
                </ul>
              )}
              <p className="amini muted">{t("analysis.hotspotsColumns")}</p>
            </section>

            <section className="apanel" aria-label={t("analysis.coupling")}>
              <h3>{t("analysis.coupling")}</h3>
              <p className="muted">{t("analysis.couplingHint")}</p>
              {data.coupling.length === 0 ? (
                <p className="muted">{t("analysis.noCoupling")}</p>
              ) : (
                <ul className="couplelist">
                  {data.coupling.map((c) => (
                    <li key={`${c.a}|${c.b}`}>
                      <div className="pair">
                        <PathButton path={c.a} onFile={onFile} />
                        <span className="muted">↔</span>
                        <PathButton path={c.b} onFile={onFile} />
                      </div>
                      <div className="pairbar">
                        <span className="share wide"><i style={{ width: `${c.percent}%` }} /></span>
                        <b>{c.percent}%</b>
                        <span className="muted">{t("analysis.commitsCount", { count: c.shared })}</span>
                      </div>
                      <span className={`chip ${c.kind === "otherFolder" ? "gone" : c.kind === "test" ? "info" : "plain"}`}>{kindText(c.kind)}</span>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </div>

          <section className="apanel" aria-label={t("analysis.folderOwners")}>
            <h3>{t("analysis.folderOwners")}</h3>
            <p className="muted">{t("analysis.folderOwnersHint")}</p>
            {data.folders.length === 0 ? (
              <p className="muted">{t("analysis.noFolders")}</p>
            ) : (
              <ul className="rowlist owners">
                {data.folders.map((f) => (
                  <li key={f.name}>
                    <code>{f.name}</code>
                    <span>{f.author}</span>
                    <span className="share wide"><i className={`lv-${f.level}`} style={{ width: `${f.share}%` }} /></span>
                    <b>{f.share}%</b>
                    <span className={`chip lv-${f.level}`}>{levelText(f.level)}</span>
                  </li>
                ))}
              </ul>
            )}
            <p className="amini muted">{t("analysis.needsBlame")}</p>
          </section>

          <section className="apanel" aria-label={t("analysis.suspects")}>
            <h3>{t("analysis.suspects")}</h3>
            <p className="muted">{t("analysis.suspectsHint")}</p>
            {data.suspects.length === 0 ? (
              <p className="muted">{t("analysis.noSuspects")}</p>
            ) : (
              <div className="atablewrap">
                <table className="atable">
                  <thead>
                    <tr>
                      <th>{t("analysis.colCommit")}</th>
                      <th>{t("analysis.message")}</th>
                      <th>{t("analysis.colReason")}</th>
                      <th>{t("analysis.colAuthor")}</th>
                      <th>{t("analysis.colDate")}</th>
                      <th>{t("analysis.colFiles")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.suspects.map((s) => (
                      <tr key={s.oid}>
                        <td><button type="button" className="plink" onClick={() => onCommit(s.oid)}>{s.oid.slice(0, 7)}</button></td>
                        <td><code>{s.subject === "" ? t("analysis.noMessage") : s.subject}</code></td>
                        <td><span className="chip gone">{reasonText(s)}</span></td>
                        <td>{s.author}</td>
                        <td className="muted">{date.format(new Date(s.time * 1000))}</td>
                        <td>{s.files}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}
      {!data && !error && <p className="muted anote">{t("analysis.loading")}</p>}
    </>
  );
}
