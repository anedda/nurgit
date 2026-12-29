import { type Area, type CommitRow, commitDetail, type FileCommit, type IgnoreScope, ignoreAdd, openDifftool, openEditor, openPath, openTerminal, restoreFile, showInFileManager, branchSwitch, branchSwitchRemote, cherryPick, revertCommit, stashApply, stashDrop, stashPop, switchDetached, tagDelete } from "../api";
import { describeError } from "../i18n";
import { codeOf } from "../lib/errors";
import { copyText } from "../lib/clipboard";
import { displayPath } from "../lib/pathText";
import { editor } from "../settings";
import { useT } from "../i18n/context";
import { type MenuItem } from "../components/ContextMenu";
import { branchesAt, mergeableAt } from "./sections";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";
import type { useNetwork } from "./useNetwork";
import type { useOperations } from "./useOperations";
import type { useRefActions } from "./useRefActions";

/** What the menus can start: the questions of the other hooks. */
type Actions = ReturnType<typeof useOperations> & ReturnType<typeof useNetwork> & ReturnType<typeof useRefActions> & { askAddRemote: () => void; goTo: (oid: string) => void };

/** The context menus of the sidebar and of a commit in the history, and the clicks on the sidebar. */
export function useMenus(core: Core, dialogs: Dialogs, a: Actions) {
  const t = useT();
  const { repo, run, refs, remotes, setError, setInfo } = core;
  const { setConfirm, setMenu, setChoice, setFileHistory } = dialogs;
  const { askSquash, pickMany, askNewBranch, askNewTag, askAddRemote, askRename, askMerge, askRebase, askRebaseInteractive, askPushTo, askForcePush, askPushTag, askSetUpstream, unsetUpstream, deleteBranch, askReset, askDeleteRemoteBranch, askDeleteRemoteTag, askSetRemoteUrl, askRenameRemote, askRemoveRemote, defaultRemote, afterOutcome, goTo } = a;

  /** Puts a text on the clipboard and says so. */
  const copy = (text: string) => void copyText(text).then((ok) => ok && setInfo(t("menu.copied")));

  /** Switches to a local branch, and the history goes to the commit that is HEAD now. */
  const switchTo = (name: string) => {
    if (!repo) return;
    const oid = refs?.branches.find((b) => b.name === name)?.oid;
    void run(() => branchSwitch(repo.root, name)).then((ok) => ok && oid && goTo(oid));
  };
  /** The same for a remote branch (a local one that follows it is made). */
  const switchToRemote = (name: string) => {
    if (!repo) return;
    const oid = refs?.remotes.find((r) => r.name === name)?.oid;
    void run(() => branchSwitchRemote(repo.root, name)).then((ok) => ok && oid && goTo(oid));
  };

  const sidebarActivate = (section: string, id: string) => {
    if (section === "branches") switchTo(id);
    else if (section === "remotes") switchToRemote(id);
  };

  /** The action an empty section offers: only the remotes do (a repository with none cannot push). */
  const sidebarEmptyAction = (section: string) => {
    if (section === "remotes") askAddRemote();
  };

  const sidebarMenu = (section: string, id: string, x: number, y: number) => {
    if (!repo) return;
    let items: MenuItem[] = [];
    if (section === "branches") {
      const isCurrent = refs?.head === id;
      const br = refs?.branches.find((b) => b.name === id);
      items = [
        { label: t("menu.switch"), disabled: isCurrent, hint: t("hint.current"), onClick: () => switchTo(id) },
        { label: t("menu.rename"), onClick: () => askRename(id) },
        { label: t("menu.copyName"), onClick: () => copy(id) },
        // What the branch follows (an entry that only says it), and the two ways to change it.
        { label: br?.upstream ? t("menu.upstreamInfo", { name: br.gone ? `${br.upstream} (${t("sb.gone")})` : br.upstream }) : t("menu.noUpstream"), separator: true, disabled: true, onClick: () => {} },
        { label: t("menu.setUpstream"), disabled: (refs?.remotes ?? []).length === 0, hint: t("hint.noRemoteBranches"), onClick: () => askSetUpstream(id) },
        { label: t("menu.unsetUpstream"), disabled: !br?.upstream, hint: t("hint.noUpstream"), onClick: () => unsetUpstream(id) },
        { label: t("menu.mergeInto"), separator: true, disabled: isCurrent || !refs?.head, hint: isCurrent ? t("hint.current") : t("hint.detached"), onClick: () => askMerge(id) },
        { label: t("menu.rebaseOnto"), disabled: isCurrent || !refs?.head, hint: isCurrent ? t("hint.current") : t("hint.detached"), onClick: () => askRebase(id) },
        { label: t("menu.rebaseInteractiveOnto"), disabled: isCurrent || !refs?.head, hint: isCurrent ? t("hint.current") : t("hint.detached"), onClick: () => askRebaseInteractive(id) },
        { label: t("menu.pushTo"), separator: true, disabled: remotes.length === 0, hint: t("hint.noRemote"), onClick: () => askPushTo(id) },
        { label: t("menu.forcePush"), disabled: !isCurrent || remotes.length === 0, hint: !isCurrent ? t("hint.onlyCurrent") : t("hint.noRemote"), onClick: askForcePush },
        { label: t("menu.delete"), danger: true, disabled: isCurrent, hint: t("hint.deleteCurrent"), onClick: () => deleteBranch(id) },
      ];
    } else if (section === "remotes") {
      items = [
        { label: t("menu.checkoutRemote"), onClick: () => switchToRemote(id) },
        { label: t("menu.copyName"), onClick: () => copy(id) },
        { label: t("menu.mergeInto"), separator: true, disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askMerge(id) },
        { label: t("menu.rebaseOnto"), disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askRebase(id) },
        { label: t("menu.rebaseInteractiveOnto"), disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askRebaseInteractive(id) },
        { label: t("menu.deleteOnServer"), danger: true, separator: true, onClick: () => askDeleteRemoteBranch(id) },
      ];
    } else if (section === "tags") {
      items = [
        { label: t("menu.copyName"), onClick: () => copy(id) },
        { label: t("menu.pushTag"), disabled: remotes.length === 0, hint: t("hint.noRemote"), onClick: () => askPushTag(id) },
        ...(defaultRemote ? [{ label: t("menu.deleteOnServer"), danger: true, separator: true, onClick: () => askDeleteRemoteTag(id) }] : []),
        {
          separator: true,
          label: t("menu.delete"),
          danger: true,
          onClick: () =>
            setConfirm({
              message: t("confirm.deleteTag", { name: id }),
              label: t("confirm.deleteTagButton"),
              run: () => run(() => tagDelete(repo.root, id)).then(() => undefined),
            }),
        },
      ];
    } else if (section === "stashes") {
      const index = Number(id);
      items = [
        { label: t("menu.apply"), onClick: () => void run(() => stashApply(repo.root, index)) },
        { label: t("menu.pop"), onClick: () => void run(() => stashPop(repo.root, index)) },
        { label: t("menu.copyName"), onClick: () => copy(`stash@{${index}}`) },
        {
          label: t("menu.delete"),
          danger: true,
          separator: true,
          onClick: () =>
            setConfirm({
              message: t("confirm.dropStash", { name: `stash@{${index}}` }),
              label: t("confirm.dropButton"),
              run: () => run(() => stashDrop(repo.root, index)).then(() => undefined),
            }),
        },
      ];
    }
    if (items.length > 0) setMenu({ x, y, items });
  };

  /** The menu of the name of a remote (the folder of its branches): the address, the name, taking it away. */
  const sidebarFolderMenu = (section: string, path: string, x: number, y: number) => {
    const remote = remotes.find((r) => r.name === path);
    if (section !== "remotes" || !remote) return;
    setMenu({
      x,
      y,
      items: [
        { label: t("menu.copyAddress"), disabled: !remote.url, onClick: () => void copyText(remote.url).then((ok) => ok && setInfo(t("menu.addressCopied"))) },
        { label: t("menu.editAddress"), onClick: () => askSetRemoteUrl(remote.name) },
        { label: t("menu.rename"), onClick: () => askRenameRemote(remote.name) },
        { label: t("menu.removeRemote"), danger: true, separator: true, onClick: () => askRemoveRemote(remote.name) },
      ],
    });
  };

  /** The arrow next to Push: the push, and the force push that is safe (it fails if the remote moved). */
  const pushMenu = (x: number, y: number) => {
    if (!repo) return;
    setMenu({
      x,
      y,
      items: [
        { label: t("tb.push"), onClick: a.doPush },
        { label: t("menu.pushTo"), disabled: !refs?.head, hint: t("hint.detached"), onClick: () => refs?.head && askPushTo(refs.head) },
        { label: t("menu.forcePush"), disabled: !refs?.head, hint: t("hint.detached"), onClick: askForcePush },
      ],
    });
  };

  /** The chip of the current branch: the local branches, to switch to one. */
  const branchMenu = (x: number, y: number) => {
    if (!repo || !refs) return;
    setMenu({
      x,
      y,
      items: refs.branches.map((br) => ({
        label: br.name,
        disabled: br.name === refs.head,
        hint: t("hint.current"),
        onClick: () => switchTo(br.name),
      })),
    });
  };

  /** The menu of several commits selected together (the newest first). */
  const rangeMenu = (rows: CommitRow[], x: number, y: number) => {
    if (!repo || rows.length < 2) return;
    setMenu({
      x,
      y,
      items: [
        { label: t("menu.squashMany", { count: rows.length }), disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askSquash(rows) },
        { label: t("menu.pickMany", { count: rows.length }), onClick: () => pickMany(rows) },
      ],
    });
  };

  /** The menu of a commit; `done` runs after an item is chosen (a dialog that opened the menu closes). */
  const commitMenu = (row: Pick<CommitRow, "oid">, x: number, y: number, done?: () => void) => {
    if (!repo) return;
    const oid = row.oid;
    const after = (items: MenuItem[]): MenuItem[] =>
      done ? items.map((i) => ({ ...i, onClick: i.onClick && (() => { i.onClick?.(); done(); }), submenu: i.submenu && after(i.submenu) })) : items;
    // The local branches on this commit can be deleted: the only one has its own entry, several are listed in a submenu.
    // The branch that is checked out is there but cannot be chosen.
    const onCommit = branchesAt(refs, oid);
    const deletable: MenuItem[] = onCommit.map((b) => ({
      label: t("menu.deleteBranchNamed", { name: b.name }),
      danger: true,
      disabled: b.name === refs?.head,
      hint: t("hint.deleteCurrent"),
      onClick: () => deleteBranch(b.name),
    }));
    // The branches on this commit can be merged by their names (the message of the merge says which one): the only one has
    // its own entry, several are listed in a submenu.
    const mergeable = mergeableAt(refs, oid);
    const mergeBranches: MenuItem[] =
      mergeable.length === 1
        ? [{ label: t("menu.mergeBranchNamed", { name: mergeable[0] }), disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askMerge(mergeable[0]) }]
        : mergeable.length > 1
          ? [{ label: t("menu.mergeBranchMenu"), disabled: !refs?.head, hint: t("hint.detached"), submenu: mergeable.map((name) => ({ label: name, onClick: () => askMerge(name) })) }]
          : [];
    const deletions: MenuItem[] =
      deletable.length > 1
        ? [{ label: t("menu.deleteBranchMenu"), separator: true, danger: true, submenu: deletable.map((d, k) => ({ ...d, label: onCommit[k].name })) }]
        : deletable.map((d) => ({ ...d, separator: true }));
    setMenu({
      x,
      y,
      items: after([
        { label: t("menu.newBranchHere"), onClick: () => askNewBranch(oid) },
        { label: t("menu.tagHere"), onClick: () => askNewTag(oid) },
        { label: t("menu.checkoutCommit"), onClick: () => void run(() => switchDetached(repo.root, oid)).then((ok) => ok && goTo(oid)) },
        { label: t("menu.cherryPick"), separator: true, onClick: () => void run(async () => afterOutcome(await cherryPick(repo.root, oid), t("op.done"))) },
        { label: t("menu.revert"), onClick: () => void run(async () => afterOutcome(await revertCommit(repo.root, oid), t("op.done"))) },
        { label: t("menu.mergeCommit"), separator: true, disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askMerge(oid, oid.slice(0, 7)) },
        ...mergeBranches,
        { label: t("menu.rebaseInteractiveFrom"), separator: true, disabled: !refs?.head, hint: t("hint.detached"), onClick: () => askRebaseInteractive(oid) },
        {
          label: t("menu.resetMenu"),
          separator: true,
          submenu: [
            { label: t("menu.resetSoft"), onClick: () => askReset(oid, "soft") },
            { label: t("menu.resetMixed"), onClick: () => askReset(oid, "mixed") },
            { label: t("menu.resetHard"), danger: true, onClick: () => askReset(oid, "hard") },
          ],
        },
        { label: t("menu.copyHash"), separator: true, onClick: () => copy(oid) },
        // The whole message, the first line and the body: read when it is asked for, so that a menu that knows only the id has it too.
        { label: t("menu.copyMessage"), onClick: () => void commitDetail(repo.root, oid).then((d) => copy(d.message)).catch(failWith) },
        ...deletions,
      ]),
    });
  };

  /** Asks before the file of the working tree is replaced by its version at a commit. */
  const askRestore = (oid: string, path: string) => {
    if (!repo) return;
    setConfirm({
      message: t("confirm.restoreFile", { path: displayPath(path), oid: oid.slice(0, 7) }),
      label: t("confirm.restoreButton"),
      run: () => run(() => restoreFile(repo.root, oid, path)).then(() => undefined),
    });
  };

  const askFileHistory = (path: string) => {
    if (!repo) return;
    setFileHistory({ repo: repo.root, path, onRestore: (c: FileCommit) => askRestore(c.oid, c.path) });
  };

  /** What a line of `.gitignore` can say about a file: this file, the files with its extension, its folder. The choice is asked. */
  const askIgnore = (path: string) => {
    if (!repo) return;
    const name = path.slice(path.lastIndexOf("/") + 1);
    const dot = name.lastIndexOf(".");
    const folder = path.lastIndexOf("/") > 0 ? path.slice(0, path.lastIndexOf("/")) : null;
    const add = (scope: IgnoreScope) => {
      setChoice(null);
      void run(async () => {
        const r = await ignoreAdd(repo.root, path, scope);
        setInfo(t(r.added ? "ignore.added" : "ignore.already", { pattern: displayPath(r.pattern) }));
      });
    };
    setChoice({
      message: t("ignore.ask", { path: displayPath(path) }),
      choices: [
        { label: t("ignore.file"), icon: "file" as const, description: `/${displayPath(path)}`, mono: true, onClick: () => add("file") },
        ...(dot > 0 && dot + 1 < name.length ? [{ label: t("ignore.extension"), icon: "pattern" as const, description: `*${displayPath(name.slice(dot))}`, mono: true, onClick: () => add("extension") }] : []),
        ...(folder ? [{ label: t("ignore.folder"), icon: "folder" as const, description: `/${displayPath(folder)}/`, mono: true, onClick: () => add("folder") }] : []),
      ],
    });
  };

  const failWith = (e: unknown) => setError(describeError(e, t));

  /** Opens a file with the program of the system; one that the system would run (a program, a script) asks first. */
  const openFile = (path: string) => {
    if (!repo) return;
    openPath(repo.root, path).catch((e: unknown) => {
      if (codeOf(e) !== "err.open.program") return failWith(e);
      setConfirm({
        message: t("confirm.openProgram", { name: displayPath(path) }),
        label: t("confirm.openProgramButton"),
        run: () => openPath(repo.root, path, true).catch(failWith),
      });
    });
  };
  /** The repository (or a folder of it) in a terminal and in the editor of the settings. */
  const openTerminalAt = (path: string) => repo && void openTerminal(repo.root, path).catch(failWith);
  const openEditorAt = (path: string) => repo && void openEditor(repo.root, path).catch(failWith);

  /**
   * The menu of a file or folder (in Changes, Filesystem and the files of a commit): the diff tool and the history, taking a file of a
   * commit back to that version (unless the commit deleted it: `deleted`), opening it (unless it is gone from the disk: `gone`) with the
   * system, the editor and a terminal, the lines of `.gitignore` for a new file (`untracked`), and the file manager.
   */
  const fileMenu = (path: string, x: number, y: number, diff?: { area: Area } | { oid: string }, opts?: { folder?: boolean; deleted?: boolean; gone?: boolean; untracked?: boolean }) => {
    if (!repo) return;
    const oid = diff && "oid" in diff ? diff.oid : null;
    const onDisk = !oid && !opts?.gone;
    const groups: MenuItem[][] = [
      [
        ...(diff ? [{ label: t("menu.openDifftool"), onClick: () => openDifftool(repo.root, path, diff).catch(failWith) }] : []),
        ...(opts?.folder ? [] : [{ label: t("menu.fileHistory"), onClick: () => askFileHistory(path) }]),
        ...(oid ? [{ label: t("menu.restoreVersion"), disabled: !!opts?.deleted, hint: t("hint.deletedHere"), onClick: () => askRestore(oid, path) }] : []),
      ],
      oid
        ? []
        : [
            ...(opts?.folder ? [] : [{ label: t("menu.open"), disabled: !onDisk, hint: t("hint.notOnDisk"), onClick: () => openFile(path) }]),
            ...(editor() ? [{ label: t("menu.openEditor"), disabled: !onDisk, hint: t("hint.notOnDisk"), onClick: () => openEditorAt(path) }] : []),
            { label: t("menu.openTerminal"), disabled: !onDisk, hint: t("hint.notOnDisk"), onClick: () => openTerminalAt(path) },
          ],
      opts?.untracked ? [{ label: t("menu.addIgnore"), onClick: () => askIgnore(path) }] : [],
      [
        { label: t("menu.copyPath"), onClick: () => copy(displayPath(path)) },
        { label: t("menu.showInFileManager"), onClick: () => showInFileManager(repo.root, path).catch(failWith) },
      ],
    ];
    const items = groups.filter((g) => g.length > 0).flatMap((g, i) => g.map((item, k) => (i > 0 && k === 0 ? { ...item, separator: true } : item)));
    setMenu({ x, y, items });
  };

  /** A file or a folder in the tree of a commit (the Files tab): what can be done with a file as it was then. */
  const commitTreeMenu = (path: string, oid: string, x: number, y: number, folder: boolean) => {
    if (!repo) return;
    const items: MenuItem[] = [
      ...(folder
        ? []
        : [
            { label: t("menu.fileHistory"), onClick: () => askFileHistory(path) },
            { label: t("menu.restoreVersion"), onClick: () => askRestore(oid, path) },
          ]),
      { label: t("menu.copyPath"), separator: !folder, onClick: () => copy(displayPath(path)) },
    ];
    setMenu({ x, y, items });
  };

  return { sidebarActivate, sidebarEmptyAction, sidebarMenu, sidebarFolderMenu, branchMenu, pushMenu, commitMenu, rangeMenu, fileMenu, commitTreeMenu, openTerminalAt, openEditorAt, askFileHistory };
}
