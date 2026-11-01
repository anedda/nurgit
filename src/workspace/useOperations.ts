import { type CommitRow, type Outcome, cherryPickMany, mergeBranch, mergeMessage, operationAbort, operationContinue, operationSkip, rebaseInteractive, rebasePlan, rebaseOnto } from "../api";
import { useT } from "../i18n/context";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";

/** Merge, rebase, and continuing or abandoning what stopped on conflicts. */
export function useOperations(core: Core, dialogs: Dialogs, setView: (view: "changes" | "history") => void) {
  const t = useT();
  const { repo, run, refs, operation, setInfo, setError } = core;
  const { setConfirm, setChoice, setPrompt, setRebasePlan } = dialogs;
  /** What to tell the user (and where to look) after something that can stop on conflicts. */
  const afterOutcome = (outcome: Outcome, done?: string) => {
    if (outcome === "conflicts") {
      setView("changes");
      setInfo(t("op.stopped"));
    } else if (outcome === "upToDate") setInfo(t("op.upToDate"));
    else if (done) setInfo(done);
  };

  /** `target` is a branch or a commit id; `shown` is what the question calls it (a short id, for a commit). */
  const askMerge = (target: string, shown = target) => {
    if (!repo) return;
    const go = (mode: "auto" | "noFastForward" | "squash") => () => {
      setChoice(null);
      void run(async () => afterOutcome(await mergeBranch(repo.root, target, mode), t("op.done")));
    };
    setChoice({
      message: t("dlg.mergeHow", { name: shown }),
      choices: [
        { label: t("dlg.mergeAuto"), icon: "merge", description: t("dlg.mergeAutoHint"), onClick: go("auto") },
        { label: t("dlg.mergeNoFf"), icon: "mergeCommit", description: t("dlg.mergeNoFfHint"), onClick: go("noFastForward") },
        { label: t("dlg.mergeSquash"), icon: "squash", description: t("dlg.mergeSquashHint"), onClick: go("squash") },
      ],
    });
  };

  const askRebase = (onto: string) => {
    if (!repo) return;
    const branchName = refs?.head ?? "HEAD";
    setConfirm({
      message: t("confirm.rebase", { branch: branchName, onto }),
      label: t("confirm.rebaseButton"),
      run: () => run(async () => afterOutcome(await rebaseOnto(repo.root, onto), t("op.done"))).then(() => undefined),
    });
  };

  /** The plan of an interactive rebase onto `onto` (a branch or a commit): the commits are listed, the user arranges them. */
  const askRebaseInteractive = (onto: string) => {
    if (!repo) return;
    void run(async () => {
      const commits = await rebasePlan(repo.root, onto);
      if (commits.length === 0) return setInfo(t("rebase.nothingToReplay", { onto }));
      setRebasePlan({
        onto,
        commits,
        start: (steps) => void run(async () => afterOutcome(await rebaseInteractive(repo.root, onto, steps), t("op.done"))),
      });
    });
  };

  /** The commits selected together (the newest first) are cherry-picked onto the current branch, the oldest first. */
  const pickMany = (rows: CommitRow[]) => {
    if (!repo) return;
    const oids = rows.map((r) => r.oid).reverse();
    void run(async () => afterOutcome(await cherryPickMany(repo.root, oids), t("op.done")));
  };

  /**
   * Joins the commits selected together (the newest first) into one: the interactive rebase opens with the oldest as it is and the others
   * as `squash`, for the user to look at (and change) before it starts. They have to follow each other on the current branch.
   */
  const askSquash = (rows: CommitRow[]) => {
    if (!repo || rows.length < 2) return;
    const onto = rows[rows.length - 1].parents[0];
    if (!onto) return setError(t("squash.root"));
    void run(async () => {
      const commits = await rebasePlan(repo.root, onto);
      const chosen = new Set(rows.map((r) => r.oid));
      const at = commits.flatMap((c, i) => (chosen.has(c.oid) ? [i] : []));
      const together = at.length === rows.length && at[at.length - 1] - at[0] === at.length - 1;
      if (!together) return setError(t("squash.notChain"));
      const preset = Object.fromEntries(at.slice(1).map((i) => [commits[i].oid, "squash" as const]));
      setRebasePlan({
        onto,
        label: onto.slice(0, 7),
        commits,
        preset,
        start: (steps) => void run(async () => afterOutcome(await rebaseInteractive(repo.root, onto, steps), t("op.done"))),
      });
    });
  };

  const continueOperation = () => {
    if (!repo || !operation) return;
    const go = (message: string | null) => run(async () => afterOutcome(await operationContinue(repo.root, message), t("op.done"))).then(() => undefined);
    if (operation.kind !== "merge") return void go(null);
    // The merge commit: git proposes a message, the user can change it.
    void mergeMessage(repo.root)
      .catch(() => null)
      .then((proposed) => {
        const [subject, ...rest] = (proposed ?? "").split("\n");
        setPrompt({
          title: t("op.mergeCommit"),
          label: t("op.mergeSubject"),
          initial: subject,
          extraText: { label: t("op.mergeBody"), initial: rest.join("\n").trim() },
          okLabel: t("op.continue"),
          run: (s, body) => go(body.trim() ? `${s}\n\n${body.trim()}` : s),
        });
      });
  };

  const skipStep = () => repo && void run(async () => afterOutcome(await operationSkip(repo.root)));

  const askAbort = () => {
    if (!repo) return;
    setConfirm({
      message: t("op.abortConfirm"),
      label: t("op.abortButton"),
      run: () => run(() => operationAbort(repo.root)).then(() => undefined),
    });
  };

  return { afterOutcome, askMerge, askRebase, askRebaseInteractive, askSquash, pickMany, continueOperation, skipStep, askAbort };
}
