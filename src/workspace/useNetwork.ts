import { branchSetUpstream, type Outcome, type PullMode, remoteAdd, remoteDeleteBranch, remoteDeleteTag, remoteFetch, remotePull, remotePush, remotePushTag, remotePushTarget, remotePushTo, remoteRemove, remoteRename, remoteSetUrl } from "../api";
import { useEffect, useState } from "react";
import { useT } from "../i18n/context";
import { codeOf } from "../lib/errors";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";

/** Remotes and the operations that talk to a server: the toolbar shows Cancel while one runs. */
export function useNetwork(core: Core, dialogs: Dialogs, afterOutcome: (outcome: Outcome, done?: string) => void) {
  const t = useT();
  const { repo, run, refs, remotes, setInfo } = core;
  const { setConfirm, setChoice, setPrompt, setPushSpec } = dialogs;
  const [netBusy, setNetBusy] = useState(false);

  /** The remote that tags and branches are deleted from when the user does not choose: origin, or the first. */
  const defaultRemote = remotes.find((r) => r.name === "origin") ?? remotes[0];

  /** One operation that talks to a server: the toolbar shows Cancel while it runs. */
  const network = (job: () => Promise<void>, done?: string) => {
    if (!repo) return;
    setNetBusy(true);
    void run(job)
      .then((ok) => ok && done && setInfo(done))
      .finally(() => setNetBusy(false));
  };

  /** One card for each remote, the usual one first: where a push or a tag goes is always the user's choice. */
  const remoteChoices = (pick: (remote: string) => void) =>
    [...remotes]
      .sort((a, b) => Number(b.name === defaultRemote?.name) - Number(a.name === defaultRemote?.name))
      .map((r) => ({ label: r.name, icon: "remote" as const, description: r.url, mono: true, onClick: () => (setChoice(null), pick(r.name)) }));
  const currentBranch = refs?.branches.find((b) => b.current);

  // A branch that follows one with another name: the push may not go there, so the button says where it goes.
  const [pushTarget, setPushTarget] = useState<string | null>(null);
  const { name: current, upstream: followed } = currentBranch ?? {};
  useEffect(() => {
    setPushTarget(null);
    if (!current || !followed || followed.endsWith(`/${current}`)) return;
    let stale = false;
    remotePushTarget(repo.root).then((to) => !stale && setPushTarget(to)).catch(() => {});
    return () => {
      stale = true;
    };
  }, [repo.root, current, followed, refs]);
  const pushTitle = !pushTarget || !current || !followed ? undefined
    : pushTarget === followed ? t("tb.pushTo", { branch: current, target: pushTarget })
    : t("tb.pushNotFollowed", { branch: current, target: pushTarget, upstream: followed });

  const doFetch = () => repo && network(() => remoteFetch(repo.root, null), t("net.fetched"));
  const doPull = () => {
    if (!repo) return;
    // A branch that follows nothing: if the server has one of the same name, offer to follow it, and then pull.
    if (currentBranch && !currentBranch.upstream) {
      const same = (refs?.remotes ?? []).filter((r) => r.name === `${r.remote}/${currentBranch.name}`);
      if (same.length > 0) {
        setChoice({
          message: t("dlg.pullLink", { branch: currentBranch.name }),
          choices: same.map((r) => ({
            label: r.name,
            icon: "remote" as const,
            description: t("dlg.pullLinkHint"),
            onClick: () => (setChoice(null), void run(() => branchSetUpstream(repo.root, currentBranch.name, r.name)).then((ok) => ok && pullNow())),
          })),
        });
        return;
      }
    }
    pullNow();
  };
  const pullNow = () => {
    if (!repo) return;
    const pull = (mode: PullMode) => async () => afterOutcome(await remotePull(repo.root, mode), t("net.pulled"));
    network(async () => {
      try {
        await pull("fastForwardOnly")();
      } catch (e) {
        if (codeOf(e) !== "err.pull.diverged") throw e;
        // The branches diverged: the user decides how to combine them.
        setChoice({
          message: t("dlg.pullDiverged", { branch: refs?.head ?? "HEAD" }),
          choices: [
            { label: t("dlg.pullMerge"), icon: "merge", description: t("dlg.pullMergeHint"), onClick: () => (setChoice(null), network(pull("merge"))) },
            { label: t("dlg.pullRebase"), icon: "rebase", description: t("dlg.pullRebaseHint"), onClick: () => (setChoice(null), network(pull("rebase"))) },
            { label: t("dlg.pullSquash"), icon: "squash", description: t("dlg.pullSquashHint"), onClick: () => (setChoice(null), network(pull("squash"))) },
          ],
        });
      }
    });
  };
  /** Pushes the current branch. One that follows nothing, with several remotes, asks where to: the first push sets what it follows. */
  const pushTo = (force: boolean) => {
    if (!repo) return;
    const send = (remote: string | null) => network(() => remotePush(repo.root, remote, force), pushTarget && current ? t("net.pushedTo", { branch: current, target: pushTarget }) : t("net.pushed"));
    if (currentBranch && !currentBranch.upstream && remotes.length > 1) {
      setChoice({ message: t("dlg.pushWhere", { branch: currentBranch.name }), choices: remoteChoices(send) });
      return;
    }
    send(null);
  };
  const doPush = () => pushTo(false);

  /** Pushes any local branch where the user says: the remote, and the branch there. */
  const askPushTo = (branch: string) => {
    if (!repo || remotes.length === 0) return;
    const upstream = refs?.branches.find((b) => b.name === branch)?.upstream ?? null;
    const own = refs?.remotes.find((r) => r.name === upstream)?.remote ?? defaultRemote?.name;
    setPushSpec({
      branch,
      remotes: [...remotes]
        .sort((a, b) => Number(b.name === own) - Number(a.name === own))
        .map(({ name }) => ({
          name,
          branches: (refs?.remotes ?? []).filter((r) => r.remote === name && r.name !== `${name}/HEAD`).map((r) => r.name.slice(name.length + 1)),
        })),
      follow: !upstream,
      run: (remote, target, follow) =>
        network(() => remotePushTo(repo.root, branch, remote, target, follow), t("net.pushedTo", { branch, target: `${remote}/${target}` })),
    });
  };

  const askForcePush = () => {
    if (!repo) return;
    setConfirm({
      message: t("confirm.forcePush", { branch: refs?.head ?? "HEAD" }),
      label: t("confirm.forcePushButton"),
      run: async () => pushTo(true),
    });
  };

  /** Pushes a tag. Which remote is always asked, the usual one first: a tag is published on purpose. */
  const askPushTag = (name: string) => {
    if (!repo || remotes.length === 0) return;
    setChoice({
      message: t("dlg.pushTag", { name }),
      choices: remoteChoices((remote) => network(() => remotePushTag(repo.root, remote, name), t("net.tagPushed", { name, remote }))),
    });
  };

  /** Which remote branch a branch follows: the one it follows now comes first. */
  const askSetUpstream = (branch: string) => {
    if (!repo || !refs) return;
    const current = refs.branches.find((b) => b.name === branch)?.upstream;
    const choices = refs.remotes
      .filter((r) => !r.name.endsWith("/HEAD"))
      .sort((a, b) => Number(b.name === current) - Number(a.name === current))
      .map((r) => ({
        label: r.name,
        icon: "remote" as const,
        description: r.name === current ? t("dlg.upstreamCurrent") : undefined,
        onClick: () => (setChoice(null), void run(() => branchSetUpstream(repo.root, branch, r.name)).then((ok) => ok && setInfo(t("net.upstreamSet", { branch, upstream: r.name })))),
      }));
    setChoice({ message: t("dlg.setUpstream", { branch }), choices });
  };
  const unsetUpstream = (branch: string) => {
    if (!repo) return;
    void run(() => branchSetUpstream(repo.root, branch, null)).then((ok) => ok && setInfo(t("net.upstreamUnset", { branch })));
  };

  const askAddRemote = () => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.addRemote"),
      label: t("dlg.remoteName"),
      initial: remotes.length === 0 ? "origin" : "",
      extraText: { label: t("dlg.remoteUrl") },
      okLabel: t("dlg.create"),
      run: (name, url) => run(() => remoteAdd(repo.root, name, url.trim())).then(() => undefined),
    });
  };

  /** The address of a remote. What is shown has the secrets of the address hidden: with one of them, the field starts empty. */
  const askSetRemoteUrl = (name: string) => {
    if (!repo) return;
    const current = remotes.find((r) => r.name === name)?.url ?? "";
    setPrompt({
      title: t("dlg.remoteAddress", { name }),
      label: t("dlg.remoteUrl"),
      initial: current.includes("***") ? "" : current,
      okLabel: t("settings.save"),
      run: (url) => (url.trim() === "" || url.trim() === current ? Promise.resolve() : run(() => remoteSetUrl(repo.root, name, url.trim())).then(() => undefined)),
    });
  };

  const askRenameRemote = (name: string) => {
    if (!repo) return;
    setPrompt({
      title: t("dlg.renameRemote"),
      label: t("dlg.name"),
      initial: name,
      okLabel: t("dlg.rename"),
      run: (next) => (next.trim() === "" || next === name ? Promise.resolve() : run(() => remoteRename(repo.root, name, next.trim())).then(() => undefined)),
    });
  };

  const askRemoveRemote = (name: string) => {
    if (!repo) return;
    setConfirm({
      message: t("confirm.removeRemote", { name }),
      label: t("confirm.removeRemoteButton"),
      run: () => run(() => remoteRemove(repo.root, name)).then(() => undefined),
    });
  };

  const askDeleteRemoteBranch = (full: string) => {
    if (!repo) return;
    const [remote, ...rest] = full.split("/");
    const name = rest.join("/");
    setConfirm({
      message: t("confirm.deleteRemoteBranch", { name: full }),
      label: t("confirm.deleteOnServerButton"),
      run: async () => network(() => remoteDeleteBranch(repo.root, remote, name)),
    });
  };

  const askDeleteRemoteTag = (name: string) => {
    if (!repo || !defaultRemote) return;
    setConfirm({
      message: t("confirm.deleteRemoteTag", { name, remote: defaultRemote.name }),
      label: t("confirm.deleteOnServerButton"),
      run: async () => network(() => remoteDeleteTag(repo.root, defaultRemote.name, name)),
    });
  };

  return { netBusy, network, defaultRemote, doFetch, doPull, doPush, pushTitle, askPushTo, askForcePush, askPushTag, askSetUpstream, unsetUpstream, askAddRemote, askSetRemoteUrl, askRenameRemote, askRemoveRemote, askDeleteRemoteBranch, askDeleteRemoteTag };
}
