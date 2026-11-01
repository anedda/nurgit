import { useEffect, useRef, useState } from "react";
import { type PlanCommit, type RebaseStep, type StepAction } from "../api";
import { useT } from "../i18n/context";

const ACTIONS: StepAction[] = ["pick", "reword", "squash", "fixup", "drop"];

interface Row {
  commit: PlanCommit;
  action: StepAction;
  message: string;
}

interface Props {
  /** What the commits are replayed onto (a branch or a commit id), for the title. */
  onto: string;
  commits: PlanCommit[];
  /** The action each commit starts with, by commit id (the others start as `pick`). */
  preset?: Record<string, StepAction>;
  onCancel: () => void;
  onStart: (steps: RebaseStep[]) => void;
}

/** The plan of an interactive rebase: the commits oldest first, an action for each, and buttons to move them. */
export default function RebaseDialog({ onto, commits, preset, onCancel, onStart }: Props) {
  const t = useT();
  const [rows, setRows] = useState<Row[]>(() => commits.map((commit) => ({ commit, action: preset?.[commit.oid] ?? "pick", message: commit.message })));
  const first = useRef<HTMLSelectElement>(null);
  useEffect(() => {
    first.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);

  const change = (i: number, patch: Partial<Row>) => setRows((rs) => rs.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  const move = (i: number, by: -1 | 1) =>
    setRows((rs) => {
      const j = i + by;
      if (j < 0 || j >= rs.length) return rs;
      const next = rs.slice();
      [next[i], next[j]] = [next[j], next[i]];
      return next;
    });

  const kept = rows.filter((r) => r.action !== "drop");
  const problem =
    kept.length === 0
      ? t("rebase.nothingLeft")
      : kept[0].action === "squash" || kept[0].action === "fixup"
        ? t("rebase.firstFold")
        : kept.some((r) => r.action === "reword" && !r.message.trim())
          ? t("rebase.emptyMessage")
          : null;

  const start = () =>
    onStart(rows.map((r) => ({ action: r.action, oid: r.commit.oid, message: r.action === "reword" ? r.message.trim() : null })));

  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onCancel()}>
      <div className="modal rebase" role="dialog" aria-modal="true" aria-label={t("rebase.title")}>
        <h2>{t("rebase.title")}</h2>
        <p className="hint">{t("rebase.hint", { onto })}</p>
        <ol className="rebaserows">
          {rows.map((r, i) => (
            <li key={r.commit.oid} className={`rebaserow ${r.action}`}>
              <div className="rebaseline">
                <select
                  ref={i === 0 ? first : undefined}
                  value={r.action}
                  aria-label={t("rebase.actionFor", { subject: r.commit.subject })}
                  onChange={(e) => change(i, { action: e.target.value as StepAction })}
                >
                  {ACTIONS.map((a) => (
                    <option key={a} value={a}>
                      {t(`rebase.action.${a}`)}
                    </option>
                  ))}
                </select>
                <code className="oid">{r.commit.oid.slice(0, 7)}</code>
                <span className="subject" title={r.commit.subject}>
                  {r.commit.subject}
                </span>
                <button type="button" aria-label={t("rebase.up", { subject: r.commit.subject })} disabled={i === 0} onClick={() => move(i, -1)}>
                  ↑
                </button>
                <button type="button" aria-label={t("rebase.down", { subject: r.commit.subject })} disabled={i === rows.length - 1} onClick={() => move(i, 1)}>
                  ↓
                </button>
              </div>
              {r.action === "reword" && (
                <textarea
                  rows={3}
                  value={r.message}
                  aria-label={t("rebase.messageFor", { subject: r.commit.subject })}
                  onChange={(e) => change(i, { message: e.target.value })}
                />
              )}
            </li>
          ))}
        </ol>
        {problem && (
          <p className="hint warn" role="alert">
            {problem}
          </p>
        )}
        <div className="modalbtns">
          <button type="button" onClick={onCancel}>
            {t("confirm.cancel")}
          </button>
          <button type="button" className="primary" disabled={problem !== null} onClick={start}>
            {t("rebase.start")}
          </button>
        </div>
      </div>
    </div>
  );
}
