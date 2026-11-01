import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { analysisSize, type BigFile, type SizeReport } from "../api";
import { describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import { formatBytes, lfsCommand, quarterLabel, removeCommand, sizeShare } from "../lib/analysisModel";
import { copyText } from "../lib/clipboard";
import { boxDetail, groupSmall, treemap } from "../lib/treemap";
import { Card } from "./AnalysisOverview";
import Banner from "../components/Banner";

interface Props {
  repo: string;
  refreshKey: string;
  /** Show this commit in the history. */
  onCommit: (oid: string) => void;
}

const MB = 1024 * 1024;
const REST = "\u0000rest";
const MINIMUMS = [1, 10, 50, 100] as const;
/** The folders under this share of the weight are drawn as one box: they would be slivers. */
const MIN_BOX_SHARE = 0.025;
/** The colours of the boxes in turn (not 5, the grey kept for "other"), so the neighbours differ. */
const CYCLE = [1, 2, 3, 4, 6];

/** The Size page: where the weight is, how it grew, and the biggest files of the history with what to do about each. */
export default function AnalysisSize({ repo, refreshKey, onCommit }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [scope, setScope] = useState<"all" | "current">("all");
  const [minMb, setMinMb] = useState<number>(10);
  const [reflog, setReflog] = useState(false);
  const [onlyHistory, setOnlyHistory] = useState(false);
  const [weigh, setWeigh] = useState<"disk" | "logical">("disk");
  const [data, setData] = useState<SizeReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [again, setAgain] = useState(0);
  const fresh = useRef(false);
  // The map is laid out in the pixels it has, so its boxes are as square as they can be and the text knows how much room it has.
  const mapRef = useRef<HTMLDivElement>(null);
  const [mapSize, setMapSize] = useState<{ w: number; h: number } | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const query = useMemo(() => ({ scope, minBytes: minMb * MB, includeReflog: reflog }), [scope, minMb, reflog]);
  useEffect(() => {
    let stale = false;
    setLoading(true);
    analysisSize(repo, query, fresh.current)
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
  const files = useMemo(() => (data?.files ?? []).filter((f) => !onlyHistory || !f.inHead), [data, onlyHistory]);
  const file: BigFile | null = files.find((f) => f.path === chosen) ?? files[0] ?? null;
  // The folders as boxes, the small ones together. `REST` stands for the folders left out of the list by Rust and for these.
  const map = useMemo(() => {
    const weight = (f: { disk: number; logical: number }) => (weigh === "disk" ? f.disk : f.logical);
    const folders = data?.folders ?? [];
    const own = folders.filter((f) => f.name !== "");
    const items = groupSmall(
      folders.map((f) => ({ id: f.name === "" ? REST : f.name, weight: weight(f) })),
      MIN_BOX_SHARE,
      REST,
    );
    const inRest = (name: string) => !items.some((i) => i.id === name);
    const merged = folders.filter((f) => f.name === "" || inRest(f.name));
    const rest = {
      name: "",
      disk: merged.reduce((a, f) => a + f.disk, 0),
      logical: merged.reduce((a, f) => a + f.logical, 0),
      files: merged.reduce((a, f) => a + f.files, 0),
      topExtensions: [] as string[],
    };
    return { boxes: mapSize ? treemap(items, mapSize.w, mapSize.h) : [], folders: [...own.filter((f) => !inRest(f.name)), ...(rest.files > 0 ? [rest] : [])] };
  }, [data, weigh, mapSize]);
  const boxes = map.boxes;
  const hasMap = (data?.folders.length ?? 0) > 0;
  useLayoutEffect(() => {
    const el = mapRef.current;
    if (!el) return;
    const read = () => setMapSize((s) => (s && Math.abs(s.w - el.clientWidth) < 1 && Math.abs(s.h - el.clientHeight) < 1 ? s : { w: el.clientWidth, h: el.clientHeight }));
    read();
    const ro = new ResizeObserver(read);
    ro.observe(el);
    return () => ro.disconnect();
  }, [hasMap]);
  const folderName = (n: string) => (n === "" ? t("analysis.otherFolders") : n === "." ? t("analysis.rootFiles") : `${n}/`);
  const date = useMemo(() => new Intl.DateTimeFormat(locale, { year: "numeric", month: "short", day: "numeric" }), [locale]);
  const maxCumulative = Math.max(1, ...(data?.growth ?? []).map((g) => g.cumulative));
  const biggestJump = Math.max(0, ...(data?.growth ?? []).map((g) => g.added));
  const step = data && data.growth.length > 12 ? Math.ceil(data.growth.length / 8) : 1;

  const copy = async (text: string) => {
    if (!(await copyText(text))) return;
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  };

  return (
    <>
      <div className="afilters">
        <label>
          <span className="muted">{t("analysis.scope")}</span>
          <select value={scope} onChange={(e) => setScope(e.target.value as "all" | "current")}>
            <option value="all">{t("analysis.scopeAll")}</option>
            <option value="current">{t("analysis.scopeCurrent")}</option>
          </select>
        </label>
        <label>
          <span className="muted">{t("analysis.minSize")}</span>
          <select value={minMb} onChange={(e) => setMinMb(Number(e.target.value))}>
            {MINIMUMS.map((m) => (
              <option key={m} value={m}>{t("analysis.overMb", { size: m })}</option>
            ))}
          </select>
        </label>
        <label className="acheck">
          <input type="checkbox" checked={onlyHistory} onChange={(e) => setOnlyHistory(e.target.checked)} />
          <span>{t("analysis.onlyHistory")}</span>
        </label>
        <label className="acheck">
          <input type="checkbox" checked={reflog} onChange={(e) => setReflog(e.target.checked)} />
          <span>{t("analysis.includeReflog")}</span>
        </label>
        <span className="grow" />
        <span className="muted astatus" role="status">{loading ? t("analysis.loadingSize") : data ? t("analysis.cached") : ""}</span>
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

      {data && (
        <div className="abody" aria-busy={loading}>
          <div className="acards">
            <Card title={t("analysis.cardGitSize")} value={formatBytes(data.repoBytes)} sub={t("analysis.objectsCount", { count: data.objects })} />
            <Card
              title={t("analysis.cardUnreachable")}
              value={formatBytes(data.unreachableBytes)}
              sub={t("analysis.unreachableSub", { count: data.unreachableObjects })}
            />
            <Card
              title={t("analysis.cardBigFiles")}
              value={String(data.over10)}
              sub={t("analysis.bigFilesSub", { over50: data.over50, over100: data.over100 })}
            />
            <Card
              title={t("analysis.cardSavings")}
              value={formatBytes(data.historyOnlyBytes)}
              sub={t("analysis.savingsSub", { share: sizeShare(data.historyOnlyBytes, data.totalDisk), size: minMb })}
            />
          </div>

          <div className="arow two">
            <section className="apanel" aria-label={t("analysis.whereWeight")}>
              <div className="aheadrow">
                <div>
                  <h3>{t("analysis.whereWeight")}</h3>
                  <p className="muted">{t("analysis.whereWeightHint")}</p>
                </div>
                <div className="viewseg" role="group" aria-label={t("analysis.whereWeight")}>
                  <button type="button" aria-pressed={weigh === "disk"} onClick={() => setWeigh("disk")}>{t("analysis.onDisk")}</button>
                  <button type="button" aria-pressed={weigh === "logical"} onClick={() => setWeigh("logical")}>{t("analysis.logical")}</button>
                </div>
              </div>
              {!hasMap ? (
                <p className="muted">{t("analysis.noFiles")}</p>
              ) : (
                <div className="treemap" ref={mapRef} role="img" aria-label={t("analysis.whereWeight")}>
                  {boxes.map((b, i) => {
                    const f = map.folders.find((x) => (x.name === "" ? REST : x.name) === b.id);
                    if (!f) return null;
                    const detail = boxDetail(b.w, b.h);
                    const total = mapSize ?? { w: 1, h: 1 };
                    const bytes = weigh === "disk" ? f.disk : f.logical;
                    return (
                      <div
                        key={b.id}
                        className={detail === 0 ? "tmbox tiny" : "tmbox"}
                        title={`${folderName(f.name)} · ${formatBytes(bytes)}`}
                        style={{
                          left: `${(b.x / total.w) * 100}%`,
                          top: `${(b.y / total.h) * 100}%`,
                          width: `${(b.w / total.w) * 100}%`,
                          height: `${(b.h / total.h) * 100}%`,
                          ["--tm" as string]: `var(--cat-${f.name === "" ? 5 : CYCLE[i % CYCLE.length]})`,
                        }}
                      >
                        {detail >= 1 && <b>{folderName(f.name)}</b>}
                        {detail >= 1 && <span>{formatBytes(bytes)}</span>}
                        {detail >= 2 && <span className="tmfoot">{[...f.topExtensions, t("analysis.filesCount", { count: f.files })].join(" · ")}</span>}
                      </div>
                    );
                  })}
                </div>
              )}
              <p className="amini">{t("analysis.totalWeight", { size: formatBytes(data.totalDisk), logical: formatBytes(data.totalLogical) })}</p>
            </section>

            <section className="apanel" aria-label={t("analysis.growth")}>
              <h3>{t("analysis.growth")}</h3>
              <p className="muted">{t("analysis.growthHint")}</p>
              {data.growth.length === 0 ? (
                <p className="muted">{t("analysis.noFiles")}</p>
              ) : (
                <div className="bars" role="img" aria-label={t("analysis.growth")}>
                  {data.growth.map((g, i) => (
                    <div key={g.quarter} className="barcol" title={`${quarterLabel(g.quarter)}: ${formatBytes(g.cumulative)} (+${formatBytes(g.added)})`}>
                      <div className={`bar${g.added > 0 && g.added === biggestJump ? " peak" : ""}`} style={{ height: `${(g.cumulative / maxCumulative) * 100}%` }} />
                      <span className="barlabel">{i % step === 0 ? quarterLabel(g.quarter) : ""}</span>
                    </div>
                  ))}
                </div>
              )}
              {biggestJump > 0 && (
                <p className="amini">
                  {t("analysis.biggestJump", { size: formatBytes(biggestJump), quarter: quarterLabel(data.growth.find((g) => g.added === biggestJump)?.quarter ?? "") })}
                </p>
              )}
            </section>
          </div>

          <div className="arow side">
            <section className="apanel" aria-label={t("analysis.biggest")}>
              <h3>{t("analysis.biggest")}</h3>
              <p className="muted">{t("analysis.biggestHint")}</p>
              {files.length === 0 ? (
                <p className="muted">{t("analysis.noBigFiles", { size: minMb })}</p>
              ) : (
                <div className="atablewrap">
                  <table className="atable files">
                    <thead>
                      <tr>
                        <th>{t("analysis.colPath")}</th>
                        <th>{t("analysis.colSize")}</th>
                        <th>{t("analysis.colDisk")}</th>
                        <th>{t("analysis.colInHead")}</th>
                        <th>{t("analysis.colVersions")}</th>
                        <th>{t("analysis.colIntroduced")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {files.map((f) => (
                        <tr key={f.path} className={f.path === file?.path ? "sel" : undefined} onClick={() => setChosen(f.path)}>
                          <td><code>{f.path}</code></td>
                          <td>{formatBytes(f.size)}</td>
                          <td className="muted">{formatBytes(f.disk)}</td>
                          <td><span className={`chip ${f.inHead ? "yes" : "gone"}`}>{f.inHead ? t("analysis.yes") : t("analysis.historyOnly")}</span></td>
                          <td>{f.versions}</td>
                          <td className="muted">
                            {f.commit ? `${f.commit.slice(0, 7)} · ${f.author ?? ""}${f.time ? ` · ${date.format(new Date(f.time * 1000))}` : ""}` : "—"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            <section className="apanel detail" aria-label={t("analysis.detail")}>
              <h3>{t("analysis.detail")}</h3>
              {!file ? (
                <p className="muted">{t("analysis.pickFile")}</p>
              ) : (
                <>
                  <code className="dpath">{file.path}</code>
                  <p><span className={`chip ${file.inHead ? "yes" : "gone"}`}>{file.inHead ? t("analysis.stillInHead") : t("analysis.historyOnly")}</span></p>
                  <dl>
                    <dt>{t("analysis.sizeDisk")}</dt>
                    <dd>{formatBytes(file.size)} / {formatBytes(file.disk)}</dd>
                    <dt>{t("analysis.versionsInHistory")}</dt>
                    <dd>{t("analysis.versionsSum", { count: file.versions, size: formatBytes(file.cumulativeDisk) })}</dd>
                    {file.commit && (
                      <>
                        <dt>{t("analysis.introducedBy")}</dt>
                        <dd><button type="button" className="plink" onClick={() => onCommit(file.commit as string)}>{file.commit.slice(0, 7)}</button></dd>
                        <dt>{t("analysis.authorDate")}</dt>
                        <dd>{file.author}{file.time ? ` · ${date.format(new Date(file.time * 1000))}` : ""}</dd>
                        <dt>{t("analysis.message")}</dt>
                        <dd>{file.subject}</dd>
                      </>
                    )}
                  </dl>
                  <div className="suggest">
                    <b>{file.inHead ? t("analysis.suggestLfs") : t("analysis.suggestRemove")}</b>
                    <p className="muted">{file.inHead ? t("analysis.suggestLfsHint") : t("analysis.suggestRemoveHint")}</p>
                    <pre>{file.inHead ? lfsCommand(file.path) : removeCommand(file.path)}</pre>
                    <button type="button" className="actbtn" onClick={() => void copy(file.inHead ? lfsCommand(file.path) : removeCommand(file.path))}>
                      {copied ? t("hist.copied") : t("analysis.copyCommand")}
                    </button>
                  </div>
                  <p className="warn">{t("analysis.rewriteWarning")}</p>
                  <p className="amini">
                    {t("analysis.savingOne")} <b>−{formatBytes(file.cumulativeDisk)}</b>
                  </p>
                  <p className="muted">{t("analysis.readOnly")}</p>
                </>
              )}
            </section>
          </div>
        </div>
      )}
      {!data && !error && <p className="muted anote">{t("analysis.loadingSize")}</p>}
    </>
  );
}
