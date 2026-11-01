import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { cancelNetwork, cloneRepository, type RepoInfo } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { folderNameFromUrl, joinPath } from "../lib/settingsModel";

interface Props {
  onCancel: () => void;
  /** The repository is cloned: the caller opens it. */
  onDone: (info: RepoInfo) => void;
}

/** Asks for the address and the place, then clones. While it runs, Stop ends it (git removes what it had made). */
export default function CloneDialog({ onCancel, onDone }: Props) {
  const t = useT();
  const [url, setUrl] = useState("");
  const [parent, setParent] = useState("");
  const [name, setName] = useState("");
  const [nameTouched, setNameTouched] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => first.current?.focus(), []);

  const changeUrl = (value: string) => {
    setUrl(value);
    if (!nameTouched) setName(folderNameFromUrl(value));
  };
  const browse = async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") setParent(picked);
    } catch (e) {
      setError(describeError(e, t));
    }
  };
  const ready = url.trim() !== "" && parent.trim() !== "" && name.trim() !== "" && !busy;
  const submit = async () => {
    if (!ready) return;
    setBusy(true);
    setError(null);
    try {
      onDone(await cloneRepository(url.trim(), joinPath(parent.trim(), name.trim())));
    } catch (e) {
      setError(describeError(e, t));
      setBusy(false);
    }
  };
  return (
    <div className="modalback">
      <form
        className="modal prompt"
        role="dialog"
        aria-modal="true"
        aria-label={t("clone.title")}
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape" && !busy) {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        <h2>{t("clone.title")}</h2>
        <label className="field">
          <span>{t("clone.url")}</span>
          <input ref={first} type="text" value={url} disabled={busy} spellCheck={false} onChange={(e) => changeUrl(e.target.value)} />
        </label>
        <label className="field">
          <span>{t("clone.parent")}</span>
          <span className="inputrow">
            <input type="text" value={parent} disabled={busy} spellCheck={false} onChange={(e) => setParent(e.target.value)} />
            <button type="button" disabled={busy} onClick={() => void browse()}>
              {t("clone.browse")}
            </button>
          </span>
        </label>
        <label className="field">
          <span>{t("clone.name")}</span>
          <input
            type="text"
            value={name}
            disabled={busy}
            spellCheck={false}
            onChange={(e) => {
              setName(e.target.value);
              setNameTouched(true);
            }}
          />
        </label>
        {busy && (
          <p className="muted" role="status">
            {t("clone.running")}
          </p>
        )}
        {error && <p className="error">{error}</p>}
        <div className="modalbtns">
          {busy ? (
            <button type="button" onClick={() => void cancelNetwork(joinPath(parent.trim(), name.trim())).catch(() => {})}>
              {t("clone.stop")}
            </button>
          ) : (
            <button type="button" onClick={onCancel}>
              {t("confirm.cancel")}
            </button>
          )}
          <button type="submit" className="primary" disabled={!ready}>
            {t("clone.go")}
          </button>
        </div>
      </form>
    </div>
  );
}
