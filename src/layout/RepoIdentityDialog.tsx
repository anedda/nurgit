import { useEffect, useRef, useState } from "react";
import { repoIdentity, setRepoIdentity, type RepoIdentity } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";

interface Props {
  repo: string;
  name: string;
  onClose: () => void;
  /** Called after the identity was saved. */
  onSaved: () => void;
}

/** The name and the email of the commits of one repository (`.git/config`); empty means the global ones. */
export default function RepoIdentityDialog({ repo, name, onClose, onSaved }: Props) {
  const t = useT();
  const [seen, setSeen] = useState<RepoIdentity | null>(null);
  const [userName, setUserName] = useState("");
  const [email, setEmail] = useState("");
  const [error, setError] = useState<string | null>(null);
  const nameInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    let stale = false;
    repoIdentity(repo)
      .then((id) => {
        if (stale) return;
        setSeen(id);
        setUserName(id.local.name ?? "");
        setEmail(id.local.email ?? "");
      })
      .catch((e) => !stale && setError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [repo, t]);

  // The fields are off until what is there has been read: the focus goes in once they are on.
  useEffect(() => {
    if (seen) nameInput.current?.focus();
  }, [seen]);

  const changed = seen !== null && (userName.trim() !== (seen.local.name ?? "") || email.trim() !== (seen.local.email ?? ""));
  const save = async () => {
    if (!changed) return onClose();
    try {
      await setRepoIdentity(repo, { name: userName.trim() || null, email: email.trim() || null });
      onSaved();
      onClose();
    } catch (e) {
      setError(describeError(e, t));
    }
  };

  // What an empty field falls back to: the global value, which the repository does not override.
  const global = (field: "name" | "email") => (seen && seen.local[field] === null ? seen.effective[field] : null);

  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form
        className="modal prompt"
        role="dialog"
        aria-modal="true"
        aria-label={t("repoId.title", { name })}
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          }
        }}
      >
        <h2>{t("repoId.title", { name })}</h2>
        <label className="field">
          <span>{t("settings.userName")}</span>
          <input type="text" value={userName} ref={nameInput} disabled={seen === null} autoComplete="off" placeholder={global("name") ?? ""} onChange={(e) => (setUserName(e.target.value), setError(null))} />
        </label>
        <label className="field">
          <span>{t("settings.userEmail")}</span>
          <input type="text" inputMode="email" value={email} disabled={seen === null} autoComplete="off" spellCheck={false} placeholder={global("email") ?? ""} onChange={(e) => (setEmail(e.target.value), setError(null))} />
        </label>
        <p className="hint muted">{t("repoId.hint")}</p>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="modalbtns">
          <button type="button" onClick={onClose}>
            {t("confirm.cancel")}
          </button>
          <button type="submit" className="primary" disabled={seen === null}>
            {t("repoId.save")}
          </button>
        </div>
      </form>
    </div>
  );
}
