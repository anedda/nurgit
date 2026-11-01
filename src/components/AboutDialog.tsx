import { useEffect, useRef } from "react";
import { useT } from "../i18n/context";
import Logo from "./Logo";

/** The version of the app and the commit it was built from (for a bug report). */
export default function AboutDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  const close = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    close.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal about" role="dialog" aria-modal="true" aria-label={t("about.title")}>
        <Logo size={64} />
        <h2>NurGit</h2>
        <p>{t("about.version", { version: __APP_VERSION__ })}</p>
        <p className="muted">{t("about.build", { commit: __BUILD_COMMIT__, date: __BUILD_DATE__ })}</p>
        <p>{t("home.tagline")}</p>
        <div className="modalbtns">
          <button ref={close} type="button" className="primary" onClick={onClose}>
            {t("about.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
