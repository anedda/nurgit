import { useEffect, useRef } from "react";
import { useT } from "../i18n/context";

interface Props {
  message: string;
  /** The button that does the destructive thing. */
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Asks before something that cannot be undone. The focus starts on Cancel, Escape cancels. */
export default function ConfirmDialog({ message, confirmLabel, onConfirm, onCancel }: Props) {
  const t = useT();
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    cancel.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);
  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onCancel()}>
      <div className="modal" role="alertdialog" aria-modal="true" aria-label={message}>
        <p>{message}</p>
        <div className="modalbtns">
          <button type="button" ref={cancel} onClick={onCancel}>
            {t("confirm.cancel")}
          </button>
          <button type="button" className="danger" onClick={onConfirm}>
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
