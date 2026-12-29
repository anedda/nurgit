import { useEffect, useRef, useState } from "react";
import { useT } from "../i18n/context";

export interface PushSpec {
  branch: string;
  /** The remotes, the proposed one first, each with the names of its branches (without the remote). */
  remotes: { name: string; branches: string[] }[];
  /** Whether "follow it from now on" starts on: when the branch follows nothing. */
  follow: boolean;
  run: (remote: string, target: string, follow: boolean) => void;
}

interface Props {
  spec: PushSpec;
  onClose: () => void;
}

/** The value of the entry that asks for a name; no branch can be called like this. */
const OTHER = " ";

/** Where to push a branch: the remote, and the branch there (one it has, or a new one). */
export default function PushDialog({ spec, onClose }: Props) {
  const t = useT();
  const [remote, setRemote] = useState(spec.remotes[0]?.name ?? "");
  const [picked, setPicked] = useState(spec.branch);
  const [typed, setTyped] = useState("");
  const [follow, setFollow] = useState(spec.follow);
  const first = useRef<HTMLSelectElement>(null);
  useEffect(() => first.current?.focus(), []);

  const there = spec.remotes.find((r) => r.name === remote)?.branches ?? [];
  const target = picked === OTHER ? typed.trim() : picked;
  const title = t("dlg.pushTo", { branch: spec.branch });
  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form
        className="modal prompt"
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onSubmit={(e) => {
          e.preventDefault();
          if (!target || !remote) return;
          onClose();
          spec.run(remote, target, follow);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          }
        }}
      >
        <h2>{title}</h2>
        <label className="field">
          <span>{t("dlg.pushRemote")}</span>
          <select
            ref={first}
            aria-label={t("dlg.pushRemote")}
            value={remote}
            onChange={(e) => {
              setRemote(e.target.value);
              // A branch of the other remote may not exist in this one.
              if (picked !== OTHER) setPicked(spec.branch);
            }}
          >
            {spec.remotes.map((r) => <option key={r.name} value={r.name}>{r.name}</option>)}
          </select>
        </label>
        <label className="field">
          <span>{t("dlg.pushTarget")}</span>
          <select aria-label={t("dlg.pushTarget")} value={picked} onChange={(e) => setPicked(e.target.value)}>
            <option value={spec.branch}>{there.includes(spec.branch) ? spec.branch : t("dlg.pushNew", { name: spec.branch })}</option>
            {there.filter((b) => b !== spec.branch).map((b) => <option key={b} value={b}>{b}</option>)}
            <option value={OTHER}>{t("dlg.pushOther")}</option>
          </select>
        </label>
        {picked === OTHER && (
          <label className="field">
            <span>{t("dlg.pushOtherName")}</span>
            <input type="text" value={typed} onChange={(e) => setTyped(e.target.value)} spellCheck={false} autoFocus />
          </label>
        )}
        <label className="check">
          <input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} />
          <span>{t("dlg.pushFollow")}</span>
        </label>
        <div className="modalbtns">
          <button type="button" onClick={onClose}>{t("confirm.cancel")}</button>
          <button type="submit" className="primary" disabled={!target}>{t("tb.push")}</button>
        </div>
      </form>
    </div>
  );
}
