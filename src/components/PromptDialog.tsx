import { useEffect, useRef, useState } from "react";
import { useT } from "../i18n/context";

export interface PromptSpec {
  title: string;
  /** The label of the main text field. */
  label: string;
  initial?: string;
  /** The text field may stay empty (a stash message). */
  optional?: boolean;
  /** A second, multi-line text field (a tag message). */
  extraText?: { label: string; initial?: string };
  /** A checkbox, with its starting state. */
  checkbox?: { label: string; initial: boolean };
  okLabel: string;
  run: (value: string, extra: string, checked: boolean) => Promise<void>;
}

interface Props {
  spec: PromptSpec;
  onCancel: () => void;
  /** Called with the answers; the dialog is closed by the caller. */
  onSubmit: (value: string, extra: string, checked: boolean) => void;
}

/** Asks for a name (and perhaps a note and a yes/no). Enter confirms, Escape cancels. */
export default function PromptDialog({ spec, onCancel, onSubmit }: Props) {
  const t = useT();
  const [value, setValue] = useState(spec.initial ?? "");
  const [extra, setExtra] = useState(spec.extraText?.initial ?? "");
  const [checked, setChecked] = useState(spec.checkbox?.initial ?? false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);
  const ready = spec.optional || value.trim() !== "";
  const submit = () => ready && onSubmit(value.trim(), extra, checked);
  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onCancel()}>
      <form
        className="modal prompt"
        role="dialog"
        aria-modal="true"
        aria-label={spec.title}
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        <h2>{spec.title}</h2>
        <label className="field">
          <span>{spec.label}</span>
          <input ref={input} type="text" value={value} onChange={(e) => setValue(e.target.value)} spellCheck={false} />
        </label>
        {spec.extraText && (
          <label className="field">
            <span>{spec.extraText.label}</span>
            <textarea rows={3} value={extra} onChange={(e) => setExtra(e.target.value)} />
          </label>
        )}
        {spec.checkbox && (
          <label className="check">
            <input type="checkbox" checked={checked} onChange={(e) => setChecked(e.target.checked)} />
            <span>{spec.checkbox.label}</span>
          </label>
        )}
        <div className="modalbtns">
          <button type="button" onClick={onCancel}>
            {t("confirm.cancel")}
          </button>
          <button type="submit" className="primary" disabled={!ready}>
            {spec.okLabel}
          </button>
        </div>
      </form>
    </div>
  );
}
