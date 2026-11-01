import { useEffect, useMemo, useRef, useState } from "react";
import { analysisProcess, type ProcessBranch, type ProcessReport } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { fixRate, formatGap, monthLabel, percentOf } from "../lib/analysisModel";
import { Card } from "./AnalysisOverview";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  branches: string[];
  current: string | null;
  refreshKey: string;
}

const PERIODS = [3, 6, 12, 24, 60, 0] as const;
const ALL = "\u0000all";
/** Above this share of corrected-soon commits a month is drawn as a warning. */
const FIX_ALERT = 0.15;
/** The colours of the types in turn (the grey 5 is kept for what is not conventional). */
const CYCLE = [1, 2, 3, 4, 6];
const SIZE_LABELS = ["1–10", "11–50", "51–200", "201–1000"] as const;

/** The Process page: messages, size of the commits, quick corrections, releases and branches left behind. */
export default function AnalysisProcess({ repo, branches, current, refreshKey }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [branch, setBranch] = useState<string>(current ?? ALL);
  const [months, setMonths] = useState<number>(24);
  const [exclude, setExclude] = useState(true);
  const [data, setData] = useState<ProcessReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [again, setAgain] = useState(0);
  const fresh = useRef(false);

  const query = useMemo(() => ({ branch: branch === ALL ? null : branch, months, excludeGenerated: exclude }), [branch, months, exclude]);
  useEffect(() => {
    let stale = false;
    setLoading(true);
    analysisProcess(repo, query, fresh.current)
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
  const bad = data ? data.commits - data.conforming : 0;
  // The types that exist, in order: the colours go by this order, so two neighbours never share one.
  const shown = data ? data.byType.filter((e) => e.count > 0) : [];
  const maxRate = data ? Math.max(FIX_ALERT * 2, ...data.fixMonths.map(fixRate)) : FIX_ALERT * 2;
  const worstMonth = data?.fixMonths.reduce<(typeof data.fixMonths)[number] | null>((w, m) => (!w || fixRate(m) > fixRate(w) ? m : w), null) ?? null;
  const step = data && data.fixMonths.length > 12 ? Math.ceil(data.fixMonths.length / 8) : 1;
  const sizeTotal = data ? data.sizeBuckets.reduce((a, b) => a + b, 0) : 0;
  const maxTagDays = data ? Math.max(1, ...data.tags.map((x) => x.daysSincePrevious ?? 0)) : 1;
  const daysAgo = (secs: number) => Math.max(0, Math.floor((Date.now() / 1000 - secs) / 86400));
  const stateChip = (b: ProcessBranch) => {
    switch (b.state) {
      case "stale":
        return { cls: "gone", text: t("analysis.stateStale", { days: daysAgo(b.time) }) };
      case "merged":
        return { cls: "info", text: t("analysis.stateMerged") };
      case "behind":
        return { cls: "gone", text: t("analysis.stateBehind", { count: b.behind }) };
      default:
        return { cls: "yes", text: t("analysis.stateActive") };
    }
  };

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
          <div className="acards">
            <Card
              title={t("analysis.cardConforming")}
              value={`${percentOf(data.conforming, data.commits)}%`}
              sub={t("analysis.conformingSub", { share: percentOf(bad, data.commits), count: bad })}
            />
            <Card title={t("analysis.cardMedianSize")} value={t("analysis.linesCount", { count: data.medianLines })} sub={t("analysis.p90Sub", { count: data.p90Lines })} />
            <Card title={t("analysis.cardGap")} value={formatGap(data.medianGapSecs)} sub={t("analysis.gapSub")} />
            <Card title={t("analysis.cardToReview")} value={String(data.flaggedBranches)} sub={t("analysis.toReviewSub", { total: data.branchCount })} />
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.conventional")}>
              <h3>{t("analysis.conventional")}</h3>
              <p className="muted">{t("analysis.conventionalHint")}</p>
              {data.commits === 0 ? (
                <p className="muted">{t("analysis.noCommits")}</p>
              ) : (
                <>
                  <div className="langbar" role="img" aria-label={t("analysis.conventional")}>
                    {shown.map((e, i) => (
                      <i key={e.name} style={{ width: `${(e.count / data.commits) * 100}%`, background: `var(--cat-${CYCLE[i % CYCLE.length]})` }} />
                    ))}
                    {bad > 0 && <i style={{ width: `${(bad / data.commits) * 100}%`, background: "var(--cat-5)" }} />}
                  </div>
                  <ul className="langlist types">
                    {shown.map((e, i) => (
                      <li key={e.name}>
                        <i style={{ background: `var(--cat-${CYCLE[i % CYCLE.length]})` }} />
                        <code>{e.name}</code>
                        <span className="muted">{e.count.toLocaleString(locale)}</span>
                        <b>{percentOf(e.count, data.commits)}%</b>
                      </li>
                    ))}
                    {bad > 0 && (
                      <li>
                        <i style={{ background: "var(--cat-5)" }} />
                        <span>{t("analysis.nonConforming")}</span>
                        <span className="muted">{bad.toLocaleString(locale)}</span>
                        <b>{percentOf(bad, data.commits)}%</b>
                      </li>
                    )}
                  </ul>
                  {data.badExamples.length > 0 && (
                    <p className="amini">
                      {t("analysis.badExamples")} {data.badExamples.map((e) => `«${e.name.length > 40 ? `${e.name.slice(0, 39)}…` : e.name}» ×${e.count}`).join(", ")}
                    </p>
                  )}
                </>
              )}
            </section>

            <section className="apanel" aria-label={t("analysis.fixRate")}>
              <h3>{t("analysis.fixRate")}</h3>
              <p className="muted">{t("analysis.fixRateHint")}</p>
              {data.fixMonths.length === 0 ? (
                <p className="muted">{t("analysis.noCommits")}</p>
              ) : (
                <div className="bars withline" role="img" aria-label={t("analysis.fixRate")} style={{ ["--alert" as string]: String(FIX_ALERT / maxRate) }}>
                  {data.fixMonths.map((m, i) => (
                    <div key={m.month} className="barcol" title={`${monthLabel(m.month, locale, true)}: ${Math.round(fixRate(m) * 100)}% · ${m.quickFixes}/${m.commits}`}>
                      <div className={`bar${fixRate(m) > FIX_ALERT ? " alert" : ""}`} style={{ height: `${(fixRate(m) / maxRate) * 100}%`, minHeight: m.quickFixes > 0 ? 3 : 0 }} />
                      <span className="barlabel">{i % step === 0 ? monthLabel(m.month, locale, i === 0 || m.month.endsWith("-01")) : ""}</span>
                    </div>
                  ))}
                </div>
              )}
              {worstMonth && fixRate(worstMonth) > 0 && (
                <p className="amini">{t("analysis.fixRateNote", { alert: Math.round(FIX_ALERT * 100), month: monthLabel(worstMonth.month, locale, true), share: Math.round(fixRate(worstMonth) * 100) })}</p>
              )}
            </section>
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.commitSize")}>
              <h3>{t("analysis.commitSize")}</h3>
              <p className="muted">{t("analysis.commitSizeHint", { median: data.medianLines, p90: data.p90Lines })}</p>
              <ul className="sizelist">
                {data.sizeBuckets.map((n, i) => (
                  <li key={i}>
                    <span>{i < SIZE_LABELS.length ? t("analysis.sizeRange", { range: SIZE_LABELS[i] }) : t("analysis.sizeOver")}</span>
                    <span className="share wide"><i style={{ width: `${percentOf(n, sizeTotal)}%` }} /></span>
                    <b>{n.toLocaleString(locale)}</b>
                    <span className="muted">{percentOf(n, sizeTotal)}%</span>
                  </li>
                ))}
              </ul>
              {data.sizeBuckets[4] > 0 && <p className="amini">{t("analysis.hugeCommits", { count: data.sizeBuckets[4] })}</p>}
            </section>

            <section className="apanel" aria-label={t("analysis.releases")}>
              <div className="aheadrow">
                <div>
                  <h3>{t("analysis.releases")}</h3>
                  <p className="muted">{t("analysis.releasesHint")}</p>
                </div>
                {data.medianTagDays !== null && <span className="amini">{t("analysis.medianInterval", { days: data.medianTagDays })}</span>}
              </div>
              {data.tags.length === 0 ? (
                <p className="muted">{t("analysis.noTags")}</p>
              ) : (
                <table className="atable">
                  <thead>
                    <tr>
                      <th>{t("analysis.colTag")}</th>
                      <th>{t("analysis.colDate")}</th>
                      <th>{t("analysis.colDaysSince")}</th>
                      <th>{t("analysis.colCommits")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.tags.map((x) => (
                      <tr key={x.name}>
                        <td><code>{x.name}</code></td>
                        <td>{date.format(new Date(x.time * 1000))}</td>
                        <td>
                          {x.daysSincePrevious === null ? "—" : (
                            <>
                              <span className="share"><i style={{ width: `${(x.daysSincePrevious / maxTagDays) * 100}%` }} /></span> {x.daysSincePrevious}
                            </>
                          )}
                        </td>
                        <td>{x.commits === null ? "—" : x.commits.toLocaleString(locale)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </section>
          </div>

          <section className="apanel" aria-label={t("analysis.branchesPanel")}>
            <h3>{t("analysis.branchesPanel")}</h3>
            <p className="muted">{t("analysis.branchesHint", { flagged: data.flaggedBranches, total: data.branchCount })}</p>
            {data.branches.length === 0 ? (
              <p className="muted">{t("analysis.noOtherBranches")}</p>
            ) : (
              <div className="atablewrap">
                <table className="atable">
                  <thead>
                    <tr>
                      <th>{t("analysis.branch")}</th>
                      <th>{t("analysis.colLastCommit")}</th>
                      <th>{t("analysis.colAheadBehind")}</th>
                      <th>{t("analysis.colState")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.branches.map((b) => {
                      const chip = stateChip(b);
                      return (
                        <tr key={b.name}>
                          <td><code>{b.name}</code></td>
                          <td className="muted">{date.format(new Date(b.time * 1000))} · {b.author}</td>
                          <td>↑{b.ahead} ↓{b.behind}</td>
                          <td><span className={`chip ${chip.cls}`}>{chip.text}</span></td>
                        </tr>
                      );
                    })}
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
