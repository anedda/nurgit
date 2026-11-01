import { useEffect, useRef, useState } from "react";
import { onGitCommand } from "../api";
import { CloseIcon, CopyIcon } from "../components/Icons";
import { useT } from "../i18n/context";
import { applyEvent, cancellable, duration, LINGER_MS, listed, toShow, type Entry } from "../lib/gitActivity";

interface Props {
  /** The root of the repository: only its commands are followed. */
  root: string;
  /** The list of the last commands is open (the button of the toolbar toggles it). */
  historyOpen: boolean;
  onHistoryOpen: (open: boolean) => void;
  onCopy: (text: string) => void;
  /** Stops what talks to a server (the toolbar has the same Cancel). */
  onCancel: () => void;
}

const MARK: Record<Entry["state"], string> = { running: "…", ok: "✓", failed: "✕", cancelled: "–" };

/**
 * The git commands of the repository, in a small panel under the toolbar. It opens by itself for a command that
 * takes a while (a fetch, a push) and for one that failed, and goes away when it is over; the list of the last commands
 * is opened by hand. It does not hold the window: it is not a dialog, and what is behind it keeps working.
 */
export default function GitActivity({ root, historyOpen, onHistoryOpen, onCopy, onCancel }: Props) {
  const t = useT();
  const [entries, setEntries] = useState<Entry[]>([]);
  const [now, setNow] = useState(() => Date.now());
  const [dismissed, setDismissed] = useState<ReadonlySet<number>>(new Set());
  const [withReads, setWithReads] = useState(false);
  // The listener below is made once per repository: it asks this for the reads.
  const withReadsRef = useRef(withReads);
  useEffect(() => {
    withReadsRef.current = withReads;
  }, [withReads]);

  // The commands are followed from here and not from the tab: each one makes several news, and only this panel changes.
  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | undefined;
    void onGitCommand((event) => {
      // A command that only looks at the repository is not kept unless the list shows them: there are dozens of them
      // after every change on the disk.
      if (event.kind === "started" && event.readOnly && !withReadsRef.current) return;
      setEntries((prev) => applyEvent(prev, event, root, Date.now()));
    }).then((un) => {
      if (stopped) un();
      else unlisten = un;
    });
    return () => {
      stopped = true;
      unlisten?.();
    };
  }, [root]);
  // The clock runs only while there is something to time or to let go.
  const busy = entries.some((e) => e.state === "running" || (e.endedAt !== null && Date.now() - e.endedAt < LINGER_MS));
  useEffect(() => {
    if (!busy) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(timer);
  }, [busy]);

  const shown = toShow(entries, now, dismissed);
  if (shown.length === 0 && !historyOpen) return null;
  const last = listed(entries, withReads).slice(-50).reverse();
  const close = () => {
    setDismissed((d) => new Set([...d, ...shown.map((e) => e.id)]));
    onHistoryOpen(false);
  };
  return (
    <aside
      className="gitact"
      role="region"
      aria-label={t("act.title")}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          close();
        }
      }}
    >
      <header>
        <b>{t("act.title")}</b>
        <span className="grow" />
        <button type="button" className="actbtn" aria-pressed={historyOpen} onClick={() => onHistoryOpen(!historyOpen)}>
          {t("act.history")}
        </button>
        <button type="button" className="actbtn icon" aria-label={t("act.close")} title={t("act.close")} onClick={close}>
          <CloseIcon size={12} />
        </button>
      </header>
      {shown.map((e) => (
        <div key={e.id} className={`actrow ${e.state}`}>
          <div className="actline">
            <span className="mark" aria-hidden>{MARK[e.state]}</span>
            <code>{e.command}</code>
            <span className="muted time">{duration(e.state === "running" ? now - e.startedAt : (e.millis ?? 0))}</span>
          </div>
          {e.state === "running" && e.line && <p className="muted progress">{e.line}</p>}
          {e.state === "failed" && e.error && <pre className="acterr">{e.error}</pre>}
          <div className="actbtns">
            {e.state === "running" && cancellable(e.command) && (
              <button type="button" className="actbtn" onClick={onCancel}>{t("tb.cancel")}</button>
            )}
            <button type="button" className="actbtn" onClick={() => onCopy(e.command)}>
              <CopyIcon size={12} /> {t("act.copy")}
            </button>
          </div>
        </div>
      ))}
      {historyOpen && (
        <section className="acthist" aria-label={t("act.history")}>
          <label className="actreads">
            <input type="checkbox" checked={withReads} onChange={(e) => setWithReads(e.target.checked)} />
            {t("act.reads")}
          </label>
          {last.length === 0 ? (
            <p className="muted">{t("act.empty")}</p>
          ) : (
            <ul>
              {last.map((e) => (
                <li key={e.id} className={e.state} title={e.error ?? undefined}>
                  <span className="mark" aria-hidden>{MARK[e.state]}</span>
                  <code>{e.command}</code>
                  <span className="muted time">{e.state === "running" ? duration(now - e.startedAt) : duration(e.millis ?? 0)}</span>
                  <button type="button" className="actbtn icon" aria-label={t("act.copy")} title={t("act.copy")} onClick={() => onCopy(e.command)}>
                    <CopyIcon size={12} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </aside>
  );
}
