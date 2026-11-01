import { useEffect, useMemo, useState } from "react";
import { conflictRead, conflictResolve, conflictResolveWhole, type Choice, type ConflictFile, type OperationKind, type Resolution } from "../api";
import { useT } from "../i18n/context";
import { describeError } from "../i18n";
import { displayPath } from "../lib/pathText";

interface Props {
  repo: string;
  path: string;
  /** Why the file is in conflict (`bothModified`, `deletedByThem`...). */
  kind: string;
  operation: OperationKind | null;
  /** Runs a change of the repository and looks again (the parent's `run`). */
  run: (job: () => Promise<void>) => Promise<boolean>;
}

type Pick = "ours" | "theirs" | "both" | "custom";

/** How many lines of an unchanged stretch are shown at each end. */
const EDGE = 2;

function Lines({ lines, className }: { lines: string[]; className?: string }) {
  return (
    <pre className={className}>
      {lines.length === 0 ? "" : lines.join("\n")}
    </pre>
  );
}

/** Resolving the conflicts of a file: one choice for each block, or a whole-file choice. */
export default function ConflictPane({ repo, path, kind, operation, run }: Props) {
  const t = useT();
  const [file, setFile] = useState<ConflictFile | null>(null);
  const [failure, setFailure] = useState<{ code?: string; message: string } | null>(null);
  const [picks, setPicks] = useState<(Pick | null)[]>([]);
  const [custom, setCustom] = useState<string[]>([]);

  // Only a file in conflict about its contents has blocks; a deleted or added one is resolved whole.
  const blocks = kind === "bothModified" || kind === "bothAdded";

  useEffect(() => {
    setFile(null);
    setFailure(null);
    if (!blocks) return;
    let stale = false;
    conflictRead(repo, path)
      .then((f) => {
        if (stale) return;
        setFile(f);
        setPicks(f.segments.filter((s) => s.kind === "conflict").map(() => null));
        setCustom(f.segments.filter((s) => s.kind === "conflict").map((s) => (s.kind === "conflict" ? s.ours.join("\n") : "")));
      })
      .catch((e) => {
        if (stale) return;
        setFailure({ code: (e as { code?: string })?.code, message: describeError(e, t) });
      });
    return () => {
      stale = true;
    };
  }, [repo, path, blocks, t]);

  const choices: Choice[] | null = useMemo(() => {
    if (!picks.length || picks.some((p) => p === null)) return null;
    return picks.map((p, i) => (p === "custom" ? { kind: "custom", text: custom[i] } : { kind: p as "ours" | "theirs" | "both" }));
  }, [picks, custom]);

  const setAll = (p: Pick) => setPicks((cur) => cur.map(() => p));
  const whole = (r: Resolution) => void run(() => conflictResolveWhole(repo, path, r));

  const rebaseNote = operation === "rebase" ? <p className="muted conflictnote">{t("conflict.rebaseNote")}</p> : null;

  // Whole-file choices: for conflicts that are not about the contents and for files that cannot be shown as text.
  if (!blocks || failure) {
    const deletedByUs = kind === "deletedByUs";
    const deletedByThem = kind === "deletedByThem";
    return (
      <div className="conflictpane">
        <h3 className="difftitle">
          <b>{displayPath(path)}</b>
        </h3>
        <p>{failure ? failure.message : t(`conflict.kind.${kind}`)}</p>
        {rebaseNote}
        <div className="conflictbtns">
          <button type="button" onClick={() => whole("ours")}>
            {deletedByUs ? t("conflict.keepDeleted") : t("conflict.useOurs")}
          </button>
          <button type="button" onClick={() => whole("theirs")}>
            {deletedByThem ? t("conflict.keepDeleted") : t("conflict.useTheirs")}
          </button>
        </div>
      </div>
    );
  }

  if (!file) return <div className="conflictpane"><div className="diffmsg">{t("conflict.loading")}</div></div>;

  let index = -1;
  return (
    <div className="conflictpane">
      <h3 className="difftitle">
        <b>{displayPath(path)}</b>
        <span className="muted">{t("conflict.count", { count: file.conflicts })}</span>
        <span className="grow" />
        <button type="button" onClick={() => setAll("ours")}>{t("conflict.allOurs")}</button>
        <button type="button" onClick={() => setAll("theirs")}>{t("conflict.allTheirs")}</button>
        <button type="button" className="primary" disabled={!choices} onClick={() => choices && void run(() => conflictResolve(repo, path, choices))}>
          {t("conflict.apply")}
        </button>
      </h3>
      {rebaseNote}
      <div className="conflictbody">
        {file.segments.map((seg, n) => {
          if (seg.kind === "text") {
            const long = seg.lines.length > EDGE * 2 + 1;
            const shown = long ? [...seg.lines.slice(0, EDGE), `… ${t("conflict.unchanged", { count: seg.lines.length - EDGE * 2 })} …`, ...seg.lines.slice(-EDGE)] : seg.lines;
            return <Lines key={n} lines={shown} className="ctext" />;
          }
          index += 1;
          const i = index;
          const pick = picks[i];
          const options: [Pick, string][] = [
            ["ours", t("conflict.useOurs")],
            ["theirs", t("conflict.useTheirs")],
            ["both", t("conflict.useBoth")],
            ["custom", t("conflict.edit")],
          ];
          return (
            <section key={n} className={pick ? "cblock resolved" : "cblock"} aria-label={t("conflict.block", { n: i + 1 })}>
              <div className="cheads">
                <span className="cours">{t("conflict.ours", { label: seg.oursLabel })}</span>
                <span className="ctheirs">{t("conflict.theirs", { label: seg.theirsLabel })}</span>
              </div>
              <div className="csides">
                <Lines lines={seg.ours} className={pick === "ours" || pick === "both" ? "cours chosen" : "cours"} />
                <Lines lines={seg.theirs} className={pick === "theirs" || pick === "both" ? "ctheirs chosen" : "ctheirs"} />
              </div>
              {seg.base && (
                <details className="cbase">
                  <summary>{t("conflict.base")}</summary>
                  <Lines lines={seg.base} />
                </details>
              )}
              <div className="cpicks" role="radiogroup" aria-label={t("conflict.block", { n: i + 1 })}>
                {options.map(([value, label]) => (
                  <button
                    key={value}
                    type="button"
                    role="radio"
                    aria-checked={pick === value}
                    className={pick === value ? "on" : undefined}
                    onClick={() => setPicks((cur) => cur.map((p, k) => (k === i ? value : p)))}
                  >
                    {label}
                  </button>
                ))}
              </div>
              {pick === "custom" && (
                <textarea
                  className="cedit"
                  aria-label={t("conflict.edit")}
                  rows={Math.max(3, custom[i].split("\n").length + 1)}
                  value={custom[i]}
                  spellCheck={false}
                  onChange={(e) => setCustom((cur) => cur.map((c, k) => (k === i ? e.target.value : c)))}
                />
              )}
            </section>
          );
        })}
      </div>
    </div>
  );
}
