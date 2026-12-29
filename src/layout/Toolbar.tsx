import BranchIcon from "../components/BranchIcon";
import { ChevronDownIcon } from "../components/Icons";
import { useT } from "../i18n/context";

const ICONS: Record<string, string> = {
  fetch: "M12 3v10m0 0l-4-4m4 4l4-4M5 19h14",
  pull: "M12 4v12m0 0l-5-5m5 5l5-5M5 20h14",
  push: "M12 20V8m0 0l-5 5m5-5l5 5M5 4h14",
  stash: "M4 7h16M6 7v12h12V7M9 11h6",
  refresh: "M20 11a8 8 0 10-2.3 5.7M20 4v7h-7",
  terminal: "M4 5h16v14H4zM8 9.5l3 2.5-3 2.5M13 15h3",
  log: "M5 6h14M5 12h14M5 18h9",
};

function Icon({ name }: { name: keyof typeof ICONS | "branch" }) {
  if (name === "branch") return <BranchIcon size={16} strokeWidth={1.7} />;
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={ICONS[name]} />
    </svg>
  );
}

interface ToolButtonProps {
  icon: keyof typeof ICONS | "branch";
  label: string;
  badge?: string;
  /** Not available yet: the button is drawn but does nothing. */
  disabled?: boolean;
  title?: string;
  /** A button on its own, with a border (Refresh), not one of a group. */
  alone?: boolean;
  onClick?: () => void;
}

function ToolButton({ icon, label, badge, disabled, title, alone, onClick }: ToolButtonProps) {
  return (
    <button type="button" className={alone ? "tool alone" : "tool"} disabled={disabled} title={title} onClick={onClick}>
      <Icon name={icon} />
      <span>{label}</span>
      {badge && <span className="badge">{badge}</span>}
    </button>
  );
}

export interface BranchState {
  /** Name of the branch, or `null` when HEAD is detached (or there is no repository). */
  name: string | null;
  detached: boolean;
  ahead: number | null;
  behind: number | null;
  /** The commit, shown instead of the name when HEAD is detached. */
  shortOid: string | null;
  /** The remote branch it follows (`origin/main`), if any. */
  upstream?: string | null;
}

interface Props {
  branch: BranchState | null;
  /** Fetch, pull, push, stash, branch: false until those features exist. */
  actionsEnabled: boolean;
  onRefresh?: () => void;
  /** A terminal in the root of the repository. */
  onTerminal?: () => void;
  /** The list of the last git commands. */
  onGitLog?: () => void;
  /** Stash and branch work already (M4); the other buttons wait for `actionsEnabled`. */
  onStash?: () => void;
  onBranch?: () => void;
  /** The chip of the current branch opens the list of the branches, under it. */
  onBranchMenu?: (x: number, y: number) => void;
  /** Fetch, pull and push (M5). Without a remote they are off, and say why. */
  onFetch?: () => void;
  onPull?: () => void;
  onPush?: () => void;
  /** What the pointer over Push says, when there is more to say than usual (where it goes). */
  pushTitle?: string;
  /** The arrow next to Push opens a menu under it: Push, Push to and Force push. */
  onPushMenu?: (x: number, y: number) => void;
  hasRemote?: boolean;
  /** A fetch, pull or push is running: Cancel shows. */
  networkBusy?: boolean;
  onCancelNetwork?: () => void;
}

/** The action bar of a repository (the tabs are in `TabBar`). */
export default function Toolbar({ branch, actionsEnabled, onRefresh, onTerminal, onGitLog, onStash, onBranch, onBranchMenu, onFetch, onPull, onPush, pushTitle, onPushMenu, hasRemote = true, networkBusy = false, onCancelNetwork }: Props) {
  const t = useT();
  const soon = actionsEnabled ? undefined : t("tb.soon");
  const label = branch ? (branch.detached ? `${t("tb.detached")} ${branch.shortOid ?? ""}`.trim() : (branch.name ?? "")) : "";
  return (
    <>
      <div className="toolbar">
        {branch && (
          <>
            <button
              type="button"
              className="branchchip"
              title={branch.upstream ? `${t("tb.currentBranch")}\n→ ${branch.upstream}` : t("tb.currentBranch")}
              aria-haspopup="menu"
              disabled={!onBranchMenu}
              onClick={(e) => {
                const box = e.currentTarget.getBoundingClientRect();
                onBranchMenu?.(box.left, box.bottom + 2);
              }}
            >
              <Icon name="branch" />
              <b>{label}</b>
              {(branch.ahead !== null || branch.behind !== null) && (
                <span className="muted">↑{branch.ahead ?? 0} ↓{branch.behind ?? 0}</span>
              )}
              <ChevronDownIcon />
            </button>
            <span className="sep" aria-hidden />
          </>
        )}
        <div className="toolgroup" role="group" aria-label={t("tb.groupNetwork")}>
        {(["fetch", "pull", "push"] as const).map((kind) => {
          const handler = { fetch: onFetch, pull: onPull, push: onPush }[kind];
          const on = !!handler && hasRemote && !networkBusy;
          const title = !handler ? soon : !hasRemote ? t("tb.noRemote") : (kind === "push" && pushTitle) || t(`tb.${kind}Title`);
          return (
            <ToolButton
              key={kind}
              icon={kind}
              label={t(`tb.${kind}`)}
              badge={kind === "push" && branch?.ahead ? String(branch.ahead) : kind === "pull" && branch?.behind ? String(branch.behind) : undefined}
              disabled={!on}
              title={title}
              onClick={handler}
            />
          );
        })}
        {onPushMenu && (
          <button
            type="button"
            className="tool splitarrow"
            aria-label={t("tb.pushMore")}
            title={t("tb.pushMore")}
            aria-haspopup="menu"
            disabled={!onPush || !hasRemote || networkBusy}
            onClick={(e) => {
              const box = e.currentTarget.getBoundingClientRect();
              onPushMenu(box.left, box.bottom + 2);
            }}
          >
            <ChevronDownIcon />
          </button>
        )}
        </div>
        {networkBusy && (
          <>
            <span className="muted netbusy" role="status">{t("tb.working")}</span>
            <button type="button" className="tool" title={t("tb.cancelTitle")} onClick={onCancelNetwork}>
              <span>{t("tb.cancel")}</span>
            </button>
          </>
        )}
        <div className="toolgroup" role="group" aria-label={t("tb.groupLocal")}>
          <ToolButton icon="stash" label={t("tb.stash")} disabled={!actionsEnabled && !onStash} title={onStash ? undefined : soon} onClick={onStash} />
          <ToolButton icon="branch" label={t("tb.branch")} disabled={!actionsEnabled && !onBranch} title={onBranch ? undefined : soon} onClick={onBranch} />
        </div>
        {(onRefresh || onTerminal || onGitLog) && <span className="grow" />}
        {onGitLog && <ToolButton icon="log" label={t("tb.gitLog")} title={t("tb.gitLogTitle")} alone onClick={onGitLog} />}
        {onTerminal && <ToolButton icon="terminal" label={t("tb.terminal")} title={t("tb.terminalTitle")} alone onClick={onTerminal} />}
        {onRefresh && <ToolButton icon="refresh" label={t("tb.refresh")} title={t("tb.refreshTitle")} alone onClick={onRefresh} />}
      </div>
    </>
  );
}
