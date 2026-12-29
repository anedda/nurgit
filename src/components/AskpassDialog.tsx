import { useEffect, useRef, useState } from "react";
import type { AskpassRequest } from "../api";
import { useT } from "../i18n/context";
import { baseName } from "../lib/settingsModel";

interface Props {
  request: AskpassRequest;
  /** The answer, or `null` when the user cancels. */
  onAnswer: (answer: string | null) => void;
}

/** Git (or ssh) asked for something while talking to a server: a user name, a password, a passphrase. */
export default function AskpassDialog({ request, onAnswer }: Props) {
  const t = useT();
  const [value, setValue] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.focus(), []);
  // Escape cancels wherever the focus is, like the other dialogs (a handler on the form needed the focus inside it).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onAnswer(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onAnswer]);
  return (
    <div className="modalback ask">
      <form
        className="modal prompt"
        role="dialog"
        aria-modal="true"
        aria-label={t("dlg.askpassTitle")}
        onSubmit={(e) => {
          e.preventDefault();
          onAnswer(value);
        }}
      >
        <h2>{t("dlg.askpassTitle")}</h2>
        {request.repo && (
          <p className="muted askrepo" title={request.repo}>
            {t("dlg.askpassRepo", { name: baseName(request.repo) })}
          </p>
        )}
        <label className="field">
          <span>{request.prompt.trim()}</span>
          <input
            ref={input}
            type={request.secret ? "password" : "text"}
            value={value}
            autoComplete="off"
            spellCheck={false}
            onChange={(e) => setValue(e.target.value)}
          />
        </label>
        <div className="modalbtns">
          <button type="button" onClick={() => onAnswer(null)}>
            {t("confirm.cancel")}
          </button>
          <button type="submit" className="primary">
            {t("dlg.askpassOk")}
          </button>
        </div>
      </form>
    </div>
  );
}
