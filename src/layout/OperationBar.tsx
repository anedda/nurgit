import type { Operation } from "../api";
import { useT } from "../i18n/context";

interface Props {
  operation: Operation;
  /** Files still in conflict. */
  conflicts: number;
  busy: boolean;
  onContinue: () => void;
  onSkip: () => void;
  onAbort: () => void;
}

/** A merge, rebase, cherry-pick or revert that stopped: what it is, what is left, and how to go on or give up. */
export default function OperationBar({ operation, conflicts, busy, onContinue, onSkip, onAbort }: Props) {
  const t = useT();
  const title = t(`op.${operation.kind}`);
  const step = operation.step && operation.total ? ` (${operation.step}/${operation.total})` : "";
  return (
    <div className="opbar" role="status">
      <b>
        {title}
        {step}
      </b>
      <span>{conflicts > 0 ? t("op.conflicts", { count: conflicts }) : t("op.resolved")}</span>
      <span className="grow" />
      <button type="button" className="primary" disabled={busy || conflicts > 0} onClick={onContinue}>
        {t("op.continue")}
      </button>
      {operation.kind === "rebase" && (
        <button type="button" disabled={busy} onClick={onSkip} title={t("op.skipTitle")}>
          {t("op.skip")}
        </button>
      )}
      <button type="button" className="danger" disabled={busy} onClick={onAbort}>
        {t("op.abort")}
      </button>
    </div>
  );
}
