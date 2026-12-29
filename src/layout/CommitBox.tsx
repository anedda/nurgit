import { useCallback, useRef, useState, type RefObject } from "react";
import Chevron from "../components/Chevron";
import ContextMenu, { type MenuItem } from "../components/ContextMenu";
import { CheckIcon, ChevronDownIcon } from "../components/Icons";
import { useT } from "../i18n/context";

interface Props {
  boxRef: RefObject<HTMLDivElement>;
  /** In pixels; `null`: what the content needs. */
  height: number | null;
  /** Closed, only the title shows; what was written stays. */
  open: boolean;
  onFold: () => void;
  /** Is there anything staged? */
  hasStaged: boolean;
  busy: boolean;
  /** Commits; true if it worked (the box is cleared), false if not (the text stays). */
  onCommit: (message: string, amend: boolean) => Promise<boolean>;
  /** The message of the last commit, to start an amend from. */
  loadLastMessage: () => Promise<string | null>;
  /** The last messages of the branch, to start from one of them; `null` if they could not be read (the parent says why). */
  loadRecentMessages: () => Promise<string[] | null>;
}

/** The length of a summary line that git tools usually warn about. */
const SUMMARY_LIMIT = 72;

const join = (summary: string, body: string) => (body.trim() ? `${summary.trim()}\n\n${body.trim()}` : summary.trim());

function split(message: string): { summary: string; body: string } {
  const [summary, ...rest] = message.split("\n");
  return { summary, body: rest.join("\n").trim() };
}

/** Summary, description and the commit button. */
export default function CommitBox({ boxRef, height, open, onFold, hasStaged, busy, onCommit, loadLastMessage, loadRecentMessages }: Props) {
  const t = useT();
  const [summary, setSummary] = useState("");
  const [body, setBody] = useState("");
  const [amend, setAmend] = useState(false);
  // What the amend filled in: if it is still there when amend is turned off, it goes away again.
  const prefilled = useRef<string | null>(null);
  const summaryRef = useRef<HTMLInputElement>(null);
  const [recent, setRecent] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null);
  const closeRecent = useCallback(() => setRecent(null), []);

  const canCommit = !busy && summary.trim() !== "" && (hasStaged || amend);
  const why = busy ? t("ch.committing") : !hasStaged && !amend ? t("ch.nothingStaged") : t("ch.commitHint");

  const submit = async () => {
    if (!canCommit) return;
    if (await onCommit(join(summary, body), amend)) {
      setSummary("");
      setBody("");
      setAmend(false);
      prefilled.current = null;
    }
  };

  const toggleAmend = async (on: boolean) => {
    setAmend(on);
    if (on) {
      if (summary.trim() === "" && body.trim() === "") {
        const last = await loadLastMessage().catch(() => null);
        if (last) {
          const parts = split(last);
          setSummary(parts.summary);
          setBody(parts.body);
          prefilled.current = last;
        }
      }
    } else if (prefilled.current !== null && join(summary, body) === prefilled.current.trim()) {
      setSummary("");
      setBody("");
      prefilled.current = null;
    }
  };

  /** A message of the list takes the place of what is written, and can be changed before the commit. */
  const takeMessage = (message: string) => {
    const parts = split(message);
    setSummary(parts.summary);
    setBody(parts.body);
    prefilled.current = null;
    summaryRef.current?.focus();
  };

  const openRecent = async (button: HTMLElement) => {
    const messages = await loadRecentMessages();
    if (messages === null) return;
    const r = button.getBoundingClientRect();
    const items = messages.map((m) => ({ label: split(m).summary, full: m, onClick: () => takeMessage(m) }));
    setRecent({ x: r.left, y: r.bottom + 2, items: items.length > 0 ? items : [{ label: t("ch.recentNone"), disabled: true }] });
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      void submit();
    }
  };

  return (
    <div className="commitbox" ref={boxRef} style={open && height !== null ? { height } : undefined}>
      <div className="commithead">
        <h3>
          <button type="button" className="sbhead" aria-expanded={open} aria-label={t("sb.fold", { title: t("ch.commitLabel") })} onClick={onFold}>
            <span className={open ? "chev open" : "chev"}><Chevron /></span>
            <span>{t("ch.commitLabel")}</span>
          </button>
        </h3>
        <span className="muted">{!open && summary.trim() ? summary : hasStaged || amend ? t("ch.commitHint") : t("ch.nothingStagedYet")}</span>
        {open && <button type="button" className="recentbtn" aria-haspopup="menu" aria-expanded={recent !== null} title={t("ch.recentHint")} onClick={(e) => void openRecent(e.currentTarget)}>
          {t("ch.recent")}
          <ChevronDownIcon size={12} />
        </button>}
      </div>
      {open && <>
      <div className="summarywrap">
        <input
          ref={summaryRef}
          className="summary"
          placeholder={t("ch.summary")}
          aria-label={t("ch.summary")}
          value={summary}
          onChange={(e) => setSummary(e.target.value)}
          onKeyDown={onKey}
        />
        <span className={`count${summary.length > SUMMARY_LIMIT ? " over" : ""}`} aria-hidden="true">
          {summary.length}/{SUMMARY_LIMIT}
        </span>
      </div>
      <textarea
        placeholder={t("ch.body")}
        rows={3}
        aria-label={t("ch.body")}
        value={body}
        onChange={(e) => setBody(e.target.value)}
        onKeyDown={onKey}
      />
      <div className="commitrow">
        <label>
          <input type="checkbox" checked={amend} onChange={(e) => void toggleAmend(e.target.checked)} /> {t("ch.amend")}
        </label>
        <button type="button" className="primary" disabled={!canCommit} title={why} onClick={() => void submit()}>
          <CheckIcon />
          {t("ch.commit")}
        </button>
      </div>
      {amend && <p className="muted amendwarn">{t("ch.amendWarn")}</p>}
      </>}
      {recent && <ContextMenu {...recent} onClose={closeRecent} />}
    </div>
  );
}
