import { useEffect, useMemo, useRef, useState } from "react";
import { analysisOverview, type Overview, type OverviewQuery } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import {
  busiestSlot,
  commitShare,
  formatBytes,
  heatLevel,
  languagePieces,
  monthExtremes,
  monthLabel,
  nightShare,
  percentChange,
} from "../lib/analysisModel";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  /** The local branches, for the filter. */
  branches: string[];
  /** The branch that is checked out (what the page looks at to begin with); `null` when HEAD is detached. */
  current: string | null;
  /** Changes when the repository moved: the numbers are asked again (kept answers are used while nothing moved). */
  refreshKey: string;
  /** A month of the chart was chosen (`2026-09`): the history is shown for it. */
  onMonth: (month: string) => void;
}

const PERIODS = [3, 6, 12, 24, 60, 0] as const;
const ALL = "\u0000all";
const DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;

export function Card({ title, value, sub }: { title: string; value: string; sub?: string }) {
  return (
    <div className="acard">
      <span className="muted">{title}</span>
      <b>{value}</b>
      {sub && <span className="muted">{sub}</span>}
    </div>
  );
}

/** The analysis of the repository: the pages are chosen over the numbers; the filters apply to all of them. */
export default function AnalysisOverview({ repo, branches, current, refreshKey, onMonth }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [branch, setBranch] = useState<string>(current ?? ALL);
  const [months, setMonths] = useState<number>(24);
  const [author, setAuthor] = useState("");
  const [path, setPath] = useState("");
  const [pathDraft, setPathDraft] = useState("");
  const [exclude, setExclude] = useState(true);
  const [data, setData] = useState<Overview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  // The press of "Recompute" that has not been answered yet: that one reads everything again.
  const [again, setAgain] = useState(0);
  const fresh = useRef(false);

  const query: OverviewQuery = useMemo(
    () => ({ branch: branch === ALL ? null : branch, months, author: author || null, path: path || null, excludeGenerated: exclude }),
    [branch, months, author, path, exclude],
  );

  useEffect(() => {
    let stale = false;
    setLoading(true);
    analysisOverview(repo, query, fresh.current)
      .then((o) => {
        if (stale) return;
        setData(o);
        setError(null);
        fresh.current = false;
        // The person chosen may not be in the new period: back to everybody.
        if (author && !o.allAuthors.includes(author)) setAuthor("");
      })
      .catch((e) => !stale && setError(describeError(e, t)))
      .finally(() => !stale && setLoading(false));
    return () => {
      stale = true;
    };
    // `author` is read inside only to repair a stale choice: it is part of `query`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repo, query, refreshKey, again, t]);

  const locale = lang === "auto" ? undefined : lang;
  const delta = data ? percentChange(data.commits, data.commitsBefore) : null;
  const { peak, low } = data ? monthExtremes(data.byMonth) : { peak: null, low: null };
  const maxMonth = data ? Math.max(1, ...data.byMonth.map((m) => m.commits)) : 1;
  const maxHeat = data ? Math.max(0, ...data.heat) : 0;
  const slot = data ? busiestSlot(data.heat) : null;
  const pieces = data ? languagePieces(data.languages) : [];
  const piecesTotal = pieces.reduce((a, p) => a + p.lines, 0);
  const langName = (n: string) => (n === "Other" ? t("analysis.langOther") : n === "Config" ? t("analysis.langConfig") : n === "Markdown and text" ? t("analysis.langText") : n);
  const step = data && data.byMonth.length > 12 ? Math.ceil(data.byMonth.length / 8) : 1;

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
          <span className="muted">{t("analysis.author")}</span>
          <select value={author} onChange={(e) => setAuthor(e.target.value)}>
            <option value="">{t("analysis.everybody", { count: data?.allAuthors.length ?? 0 })}</option>
            {(data?.allAuthors ?? []).map((a) => (
              <option key={a} value={a}>{a}</option>
            ))}
          </select>
        </label>
        <label>
          <span className="muted">{t("analysis.path")}</span>
          <input
            type="text"
            value={pathDraft}
            spellCheck={false}
            placeholder="src/, docs/"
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
        <button type="button" className="actbtn" disabled={loading} onClick={() => {
            fresh.current = true;
            setAgain((n) => n + 1);
          }}>
          {t("analysis.recompute")}
        </button>
      </div>

      {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}
      {data?.truncated && <div className="banner info" role="status">{t("analysis.truncated", { count: data.commits })}</div>}

      {data && (
        <div className="abody" aria-busy={loading}>
          <div className="acards">
            <Card
              title={t("analysis.cardCommits")}
              value={String(data.commits)}
              sub={delta === null ? undefined : t("analysis.vsBefore", { change: `${delta > 0 ? "+" : ""}${delta}%` })}
            />
            <Card title={t("analysis.cardPeople")} value={String(data.contributors)} sub={t("analysis.activeLastMonth", { count: data.activeLastMonth })} />
            <Card
              title={t("analysis.cardSize")}
              value={formatBytes(data.repoBytes)}
              sub={data.prunableObjects > 0 ? t("analysis.prunable", { count: data.prunableObjects }) : t("analysis.looseObjects", { count: data.looseObjects })}
            />
            <Card title={t("analysis.cardBranches")} value={String(data.branches)} sub={t("analysis.staleMerged", { stale: data.staleBranches, merged: data.mergedBranches })} />
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.commitsOverTime")}>
              <h3>{t("analysis.commitsOverTime")}</h3>
              <p className="muted">{t("analysis.byMonthHint")} {t("analysis.byMonthClick")}</p>
              {peak && low && data.commits > 0 && (
                <p className="amini">
                  {t("analysis.peak")} <b>{monthLabel(peak.month, locale, true)} · {peak.commits}</b> &nbsp;·&nbsp; {t("analysis.low")} <b>{monthLabel(low.month, locale, true)} · {low.commits}</b>
                </p>
              )}
              {data.byMonth.length === 0 ? (
                <p className="muted">{t("analysis.noCommits")}</p>
              ) : (
                <div className="bars" role="img" aria-label={t("analysis.commitsOverTime")}>
                  {data.byMonth.map((m, i) => (
                    <button key={m.month} type="button" className="barcol" disabled={m.commits === 0} title={`${monthLabel(m.month, locale, true)}: ${t("analysis.commitsCount", { count: m.commits })}`} onClick={() => onMonth(m.month)}>
                      <div className={`bar${peak?.month === m.month ? " peak" : ""}`} style={{ height: `${Math.max(m.commits > 0 ? 3 : 0, (m.commits / maxMonth) * 100)}%` }} />
                      <span className="barlabel">{i % step === 0 ? monthLabel(m.month, locale, i === 0 || m.month.endsWith("-01")) : ""}</span>
                    </button>
                  ))}
                </div>
              )}
            </section>

            <section className="apanel" aria-label={t("analysis.whenTheyWork")}>
              <h3>{t("analysis.whenTheyWork")}</h3>
              <p className="muted">{t("analysis.heatHint")}</p>
              <div className="heat" role="img" aria-label={t("analysis.whenTheyWork")}>
                {DAYS.map((d, di) => (
                  <div key={d} className="heatrow">
                    <span className="muted">{t(`analysis.day.${d}`)}</span>
                    {Array.from({ length: 24 }, (_, h) => {
                      const v = data.heat[di * 24 + h] ?? 0;
                      return <i key={h} data-level={heatLevel(v, maxHeat)} title={`${t(`analysis.day.${d}`)} ${String(h).padStart(2, "0")}:00 · ${t("analysis.commitsCount", { count: v })}`} />;
                    })}
                  </div>
                ))}
                <div className="heatrow axis">
                  <span />
                  {Array.from({ length: 24 }, (_, h) => (
                    <span key={h} className="muted">{h % 6 === 0 ? h : ""}</span>
                  ))}
                </div>
              </div>
              {slot && (
                <p className="amini">
                  {t("analysis.busiest", { day: t(`analysis.dayLong.${DAYS[slot.day]}`), from: slot.from, to: slot.to, share: slot.share })} {t("analysis.nightShare", { share: nightShare(data.heat) })}
                </p>
              )}
            </section>
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.contributors")}>
              <h3>{t("analysis.contributors")}</h3>
              <p className="muted">{t("analysis.contributorsHint")}</p>
              {data.commits > 0 && <p className="amini">{t("analysis.busFactor", { count: data.busFactor })}</p>}
              <table className="atable">
                <thead>
                  <tr>
                    <th>{t("analysis.colAuthor")}</th>
                    <th>{t("analysis.colCommits")}</th>
                    <th>{t("analysis.colLines")}</th>
                    <th>{t("analysis.colFiles")}</th>
                    <th>{t("analysis.colShare")}</th>
                  </tr>
                </thead>
                <tbody>
                  {data.authors.map((a) => (
                    <tr key={a.name}>
                      <td>{a.name}</td>
                      <td>{a.commits}</td>
                      <td><span className="plus">+{a.added.toLocaleString(locale)}</span> <span className="minus">−{a.removed.toLocaleString(locale)}</span></td>
                      <td>{a.files.toLocaleString(locale)}</td>
                      <td>
                        <span className="share"><i style={{ width: `${commitShare(a, data.commits)}%` }} /></span> {commitShare(a, data.commits)}%
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>

            <section className="apanel" aria-label={t("analysis.languages")}>
              <h3>{t("analysis.languages")}</h3>
              <p className="muted">{t("analysis.languagesHint", { lines: data.totalLines.toLocaleString(locale) })}</p>
              {piecesTotal === 0 ? (
                <p className="muted">{t("analysis.noCode")}</p>
              ) : (
                <>
                  <div className="langbar" role="img" aria-label={t("analysis.languages")}>
                    {pieces.map((p, i) => (
                      <i key={p.name || "rest"} style={{ width: `${(p.lines / piecesTotal) * 100}%`, background: `var(--cat-${p.rest ? 5 : (i % 4) + 1 + (i >= 4 ? 1 : 0)})` }} />
                    ))}
                  </div>
                  <ul className="langlist">
                    {data.languages.map((l, i) => {
                      const piece = Math.min(i, 5);
                      return (
                        <li key={l.name}>
                          <i style={{ background: `var(--cat-${piece < 5 ? (piece % 4) + 1 + (piece >= 4 ? 1 : 0) : 5})` }} />
                          <span>{langName(l.name)}</span>
                          <span className="muted">{t("analysis.linesCount", { count: l.lines })}</span>
                          <b>{Math.round((l.lines / data.totalLines) * 100)}%</b>
                        </li>
                      );
                    })}
                  </ul>
                </>
              )}
            </section>
          </div>
        </div>
      )}
      {!data && !error && <p className="muted anote">{t("analysis.loading")}</p>}
    </>
  );
}
