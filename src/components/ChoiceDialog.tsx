import { useEffect, useRef } from "react";
import { CloudIcon, CommitIcon, FileIcon, FolderIcon, MergeIcon, PatternIcon, RebaseIcon, SquashIcon } from "./Icons";
import { useT } from "../i18n/context";

/** The pictures an answer can have. */
const ICONS = {
  merge: MergeIcon,
  mergeCommit: CommitIcon,
  squash: SquashIcon,
  rebase: RebaseIcon,
  file: FileIcon,
  pattern: PatternIcon,
  folder: FolderIcon,
  remote: CloudIcon,
};

export interface Choice {
  /** A short name for the answer. */
  label: string;
  /** A picture before it. */
  icon?: keyof typeof ICONS;
  /** What it does, in a line under the name (or what it will touch: a pattern). */
  description?: string;
  /** The description is code (a pattern, a path): it is written as such. */
  mono?: boolean;
  onClick: () => void;
}

interface Props {
  message: string;
  choices: Choice[];
  onCancel: () => void;
}

/**
 * A question with more than two answers (merge or rebase?): each answer is a row with its name and what it does, the first
 * one (the usual) marked, and Cancel under them. The focus starts on the first answer; Escape cancels.
 */
export default function ChoiceDialog({ message, choices, onCancel }: Props) {
  const t = useT();
  const first = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    first.current?.focus();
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
      <div className="modal choice" role="dialog" aria-modal="true" aria-label={message}>
        <p>{message}</p>
        <div className="choiceopts">
          {choices.map((c, i) => {
            const Icon = c.icon ? ICONS[c.icon] : null;
            return (
              <button key={c.label} type="button" className={i === 0 ? "choiceopt usual" : "choiceopt"} ref={i === 0 ? first : undefined} onClick={c.onClick}>
                {Icon && (
                  <span className="choiceicon" aria-hidden>
                    <Icon size={16} />
                  </span>
                )}
                <span className="choicetext">
                  <b>{c.label}</b>
                  {c.description && <span className={c.mono ? "muted mono" : "muted"}>{c.description}</span>}
                </span>
              </button>
            );
          })}
        </div>
        <div className="modalbtns">
          <button type="button" onClick={onCancel}>
            {t("confirm.cancel")}
          </button>
        </div>
      </div>
    </div>
  );
}
