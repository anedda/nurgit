import { useEffect, useMemo, useState } from "react";
import { analysisHygiene, type CleanBranch, type HygieneReport, type NameProblem } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { chmodCommand, deleteLocalCommand, deleteRemoteCommand, untrackCommand } from "../lib/analysisModel";
import { copyText } from "../lib/clipboard";
import { displayPath } from "../lib/pathText";
import { Card } from "./AnalysisOverview";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  refreshKey: string;
}

/** A button that puts a command on the clipboard (the page never runs anything). */
function CopyButton({ command }: { command: string }) {
  const t = useT();
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="actbtn small"
      title={command}
      onClick={async () => {
        if (!(await copyText(command))) return;
        setDone(true);
        window.setTimeout(() => setDone(false), 1200);
      }}
    >
      {done ? t("hist.copied") : t("analysis.copyCommand")}
    </button>
  );
}

/** "And N more" under a list that was cut. */
function More({ shown, total }: { shown: number; total: number }) {
  const t = useT();
  return total > shown ? <p className="amini muted">{t("analysis.andMore", { count: total - shown })}</p> : null;
}

/** The Hygiene page: branches to clean up, and files and names that are a nuisance. */
export default function AnalysisHygiene({ repo, refreshKey }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [data, setData] = useState<HygieneReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [again, setAgain] = useState(0);

  useEffect(() => {
    let stale = false;
    setLoading(true);
    analysisHygiene(repo)
      .then((r) => {
        if (stale) return;
        setData(r);
        setError(null);
      })
      .catch((e) => !stale && setError(describeError(e, t)))
      .finally(() => !stale && setLoading(false));
    return () => {
      stale = true;
    };
  }, [repo, refreshKey, again, t]);

  const locale = lang === "auto" ? undefined : lang;
  const date = useMemo(() => new Intl.DateTimeFormat(locale, { year: "numeric", month: "short", day: "numeric" }), [locale]);
  const problemText = (p: NameProblem) => t(`analysis.problem.${p}`);
  const stateChip = (b: CleanBranch) => {
    const days = Math.max(0, Math.floor((Date.now() / 1000 - b.time) / 86400));
    switch (b.state) {
      case "stale":
        return { cls: "gone", text: t("analysis.stateStale", { days }) };
      case "merged":
        return { cls: "info", text: t("analysis.stateMerged") };
      case "behind":
        return { cls: "gone", text: t("analysis.stateBehind", { count: b.behind }) };
      default:
        return { cls: "yes", text: t("analysis.stateActive") };
    }
  };
  const nameIssues = data ? data.caseGroups.length + data.badNamesTotal : 0;
  const branchIssues = data ? data.remoteFlagged + data.goneBranches.length : 0;

  return (
    <>
      <div className="afilters">
        <span className="muted">{t("analysis.hygieneHint")}</span>
        <span className="grow" />
        <span className="muted astatus" role="status">{loading ? t("analysis.loading") : ""}</span>
        <button type="button" className="actbtn" disabled={loading} onClick={() => setAgain((n) => n + 1)}>
          {t("analysis.recompute")}
        </button>
      </div>

      {error && <Banner kind="error" onClose={() => setError(null)}>{error}</Banner>}

      {data && (
        <div className="abody" aria-busy={loading}>
          <div className="acards">
            <Card title={t("analysis.cardTracked")} value={data.files.toLocaleString(locale)} sub={t("analysis.trackedSub", { crlf: data.eol.crlf, mixed: data.eol.mixed })} />
            <Card title={t("analysis.cardIgnored")} value={String(data.trackedIgnoredTotal)} sub={t("analysis.ignoredSub")} />
            <Card title={t("analysis.cardNames")} value={String(nameIssues)} sub={t("analysis.namesSub")} />
            <Card title={t("analysis.cardCleanup")} value={String(branchIssues)} sub={t("analysis.cleanupSub", { remote: data.remoteFlagged, gone: data.goneBranches.length })} />
          </div>

          <section className="apanel" aria-label={t("analysis.cleanupPanel")}>
            <h3>{t("analysis.cleanupPanel")}</h3>
            <p className="muted">{t("analysis.cleanupHint", { flagged: data.remoteFlagged, total: data.remoteBranchCount })}</p>
            {data.remoteBranches.length === 0 ? (
              <p className="muted">{t("analysis.noRemoteBranches")}</p>
            ) : (
              <div className="atablewrap">
                <table className="atable remotes">
                  <thead>
                    <tr>
                      <th>{t("analysis.colRemoteBranch")}</th>
                      <th>{t("analysis.colLastCommit")}</th>
                      <th>{t("analysis.colAheadBehind")}</th>
                      <th>{t("analysis.colState")}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {data.remoteBranches.map((b) => {
                      const chip = stateChip(b);
                      return (
                        <tr key={b.name}>
                          <td><code>{b.name}</code></td>
                          <td className="muted">{date.format(new Date(b.time * 1000))} · {b.author}</td>
                          <td>↑{b.ahead} ↓{b.behind}</td>
                          <td><span className={`chip ${chip.cls}`}>{chip.text}</span></td>
                          <td>{b.state !== "active" && <CopyButton command={deleteRemoteCommand(b.remote, b.name.slice(b.remote.length + 1))} />}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
            <h4>{t("analysis.goneTitle")}</h4>
            <p className="muted">{t("analysis.goneHint")}</p>
            {data.goneBranches.length === 0 ? (
              <p className="muted">{t("analysis.noGone")}</p>
            ) : (
              <ul className="rowlist gone">
                {data.goneBranches.map((g) => (
                  <li key={g.name}>
                    <code>{g.name}</code>
                    <span className="muted">{g.upstream}</span>
                    <span className={`chip ${g.merged ? "info" : "gone"}`}>{g.merged ? t("analysis.goneMerged") : t("analysis.goneUnmerged", { count: g.ahead })}</span>
                    {g.merged ? <CopyButton command={deleteLocalCommand(g.name)} /> : <span />}
                  </li>
                ))}
              </ul>
            )}
          </section>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.ignoredPanel")}>
              <h3>{t("analysis.ignoredPanel")}</h3>
              <p className="muted">{t("analysis.ignoredHint")}</p>
              {data.trackedIgnored.length === 0 ? (
                <p className="muted">{t("analysis.noneFound")}</p>
              ) : (
                <ul className="rowlist paths">
                  {data.trackedIgnored.map((p) => (
                    <li key={p}>
                      <code title={displayPath(p)}>{displayPath(p)}</code>
                      <CopyButton command={untrackCommand(displayPath(p))} />
                    </li>
                  ))}
                </ul>
              )}
              <More shown={data.trackedIgnored.length} total={data.trackedIgnoredTotal} />
            </section>

            <section className="apanel" aria-label={t("analysis.namesPanel")}>
              <h3>{t("analysis.namesPanel")}</h3>
              <p className="muted">{t("analysis.namesHint")}</p>
              {nameIssues === 0 ? (
                <p className="muted">{t("analysis.noneFound")}</p>
              ) : (
                <>
                  {data.caseGroups.length > 0 && (
                    <>
                      <h4>{t("analysis.caseTitle")}</h4>
                      <ul className="rowlist paths">
                        {data.caseGroups.map((g) => (
                          <li key={g.paths.join("|")}>
                            <code>{g.paths.map(displayPath).join("  ≠  ")}</code>
                          </li>
                        ))}
                      </ul>
                    </>
                  )}
                  {data.badNames.length > 0 && (
                    <>
                      <h4>{t("analysis.badNamesTitle")}</h4>
                      <ul className="rowlist paths">
                        {data.badNames.map((b) => (
                          <li key={b.path}>
                            <code title={displayPath(b.path)}>{displayPath(b.path)}</code>
                            <span>{b.problems.map((p) => <span key={p} className="chip gone">{problemText(p)}</span>)}</span>
                          </li>
                        ))}
                      </ul>
                      <More shown={data.badNames.length} total={data.badNamesTotal} />
                    </>
                  )}
                </>
              )}
            </section>
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.eolPanel")}>
              <h3>{t("analysis.eolPanel")}</h3>
              <p className="muted">{t("analysis.eolHint", { lf: data.eol.lf, crlf: data.eol.crlf, mixed: data.eol.mixed })}</p>
              {data.mixedEol.length === 0 ? (
                <p className="muted">{t("analysis.noneFound")}</p>
              ) : (
                <ul className="rowlist paths">
                  {data.mixedEol.map((p) => (
                    <li key={p}>
                      <code title={displayPath(p)}>{displayPath(p)}</code>
                    </li>
                  ))}
                </ul>
              )}
              <More shown={data.mixedEol.length} total={data.eol.mixed} />
            </section>

            <section className="apanel" aria-label={t("analysis.execPanel")}>
              <h3>{t("analysis.execPanel")}</h3>
              <p className="muted">{t("analysis.execHint")}</p>
              {data.oddExec.length === 0 ? (
                <p className="muted">{t("analysis.noneFound")}</p>
              ) : (
                <ul className="rowlist paths">
                  {data.oddExec.map((p) => (
                    <li key={p}>
                      <code title={displayPath(p)}>{displayPath(p)}</code>
                      <CopyButton command={chmodCommand(displayPath(p))} />
                    </li>
                  ))}
                </ul>
              )}
              <More shown={data.oddExec.length} total={data.oddExecTotal} />
            </section>
          </div>
          <p className="muted amini">{t("analysis.readOnly")}</p>
        </div>
      )}
      {!data && !error && <p className="muted anote">{t("analysis.loading")}</p>}
    </>
  );
}
