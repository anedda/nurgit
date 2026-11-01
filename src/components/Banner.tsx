import type { ReactNode } from "react";
import { useT } from "../i18n/context";
import { CloseIcon } from "./Icons";

interface Props {
  /** An error (red) or a note (green). */
  kind: "error" | "info";
  /** Closes the bar; without it the bar has no button (what it says is not up to the user to dismiss). */
  onClose?: () => void;
  children: ReactNode;
}

/** A bar over a view: what went wrong, or what was done. It has a cross to close it, when it can be closed. */
export default function Banner({ kind, onClose, children }: Props) {
  const t = useT();
  return (
    <div className={`banner ${kind}`} role={kind === "error" ? "alert" : "status"}>
      <span className="bannertext">{children}</span>
      {onClose && (
        <button type="button" className="bannerclose" aria-label={t("banner.close")} title={t("banner.close")} onClick={onClose}>
          <CloseIcon size={12} />
        </button>
      )}
    </div>
  );
}
