import { useRef, useState } from "react";
import { CheckIcon } from "../components/Icons";
import { useT } from "../i18n/context";

interface Props {
  /** Is there anything staged? */
  hasStaged: boolean;
  busy: boolean;
  /** Commits; true if it worked (the box is cleared), false if not (the text stays). */
  onCommit: (message: string, amend: boolean) => Promise<boolean>;
  /** The message of the last commit, to start an amend from. */
  loadLastMessage: () => Promise<string | null>;
}

/** The length of a summary line that git tools usually warn about. */
const SUMMARY_LIMIT = 72;

const join = (summary: string, body: string) => (body.trim() ? `${summary.trim()}\n\n${body.trim()}` : summary.trim());

function split(message: string): { summary: string; body: string } {
  const [summary, ...rest] = message.split("\n");
  return { summary, body: rest.join("\n").trim() };
}

/** Summary, description and the commit button. */
export default function CommitBox({ hasStaged, busy, onCommit, loadLastMessage }: Props) {
  const t = useT();
  const [summary, setSummary] = useState("");
  const [body, setBody] = useState("");
  const [amend, setAmend] = useState(false);
  // What the amend filled in: if it is still there when amend is turned off, it goes away again.
  const prefilled = useRef<string | null>(null);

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

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      void submit();
    }
  };

  return (
    <div className="commitbox">
      <div className="commithead">
        <span className="label">{t("ch.commitLabel")}</span>
        <span className="muted">{hasStaged || amend ? t("ch.commitHint") : t("ch.nothingStagedYet")}</span>
      </div>
      <div className="summarywrap">
        <input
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
    </div>
  );
}
