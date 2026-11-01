import { type ResetMode, branchCreate, branchDelete, branchRename, resetTo, stashPush, tagCreate } from "../api";
import { useT } from "../i18n/context";
import { codeOf } from "../lib/errors";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";

/** Branches, tags, stashes and reset: the questions asked and the commands sent. */
export function useRefActions(core: Core, dialogs: Dialogs, goTo: (oid: string) => void) {
  const t = useT();
  const { repo, run, refs, status } = core;
  const { setPrompt, setConfirm } = dialogs;
  const shortId = (oid: string) => oid.slice(0, 7);

  const askNewBranch = (start: string | null) => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.newBranch"),
      label: t("dlg.name"),
      checkbox: { label: t("dlg.switchAfter"), initial: true },
      okLabel: t("dlg.create"),
      run: (name, _extra, switchTo) =>
        run(() => branchCreate(repo.root, name, start, switchTo)).then((ok) => {
          // Switched to the new branch: the history goes to where it starts (HEAD, when no commit was named).
          const at = start ?? status?.branch.oid ?? null;
          if (ok && switchTo && at) goTo(at);
        }),
    });
  };

  const askRename = (name: string) => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.renameBranch"),
      label: t("dlg.name"),
      initial: name,
      okLabel: t("dlg.rename"),
      run: (next) => (next === name ? Promise.resolve() : run(() => branchRename(repo.root, name, next)).then(() => undefined)),
    });
  };

  const askNewTag = (target: string | null) => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.newTag"),
      label: t("dlg.name"),
      extraText: { label: t("dlg.tagMessage") },
      okLabel: t("dlg.create"),
      run: (name, message) => run(() => tagCreate(repo.root, name, target, message.trim() || null)).then(() => undefined),
    });
  };

  const askStash = () => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.stash"),
      label: t("dlg.stashMessage"),
      optional: true,
      checkbox: { label: t("dlg.stashUntracked"), initial: false },
      okLabel: t("dlg.stashButton"),
      run: (message, _extra, untracked) => run(() => stashPush(repo.root, message || null, untracked)).then(() => undefined),
    });
  };

  /** Deleting a branch whose commits are on no other branch asks first; one that is merged goes without a question. */
  const deleteBranch = (name: string) => {
    if (!repo) return;
    void run(async () => {
      try {
        await branchDelete(repo.root, name, false);
      } catch (e) {
        if (codeOf(e) !== "err.branch.notMerged") throw e;
        setConfirm({
          message: t("confirm.forceDeleteBranch", { name }),
          label: t("confirm.forceDeleteButton"),
          run: () => run(() => branchDelete(repo.root, name, true)).then(() => undefined),
        });
      }
    });
  };

  const askReset = (oid: string, mode: ResetMode) => {
    if (!repo) return;
    const go = () => run(() => resetTo(repo.root, oid, mode)).then(() => undefined);
    if (mode !== "hard") return void go();
    setConfirm({
      message: t("confirm.resetHard", { branch: refs?.head ?? "HEAD", oid: shortId(oid) }),
      label: t("confirm.resetHardButton"),
      run: go,
    });
  };

  return { askNewBranch, askRename, askNewTag, askStash, deleteBranch, askReset };
}
