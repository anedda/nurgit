import { openRepository, type RepoInfo, showInFileManager, type Submodule, submoduleAdd, submoduleAdvance, submoduleRemove, submoduleSync, submoduleUpdate } from "../api";
import { type MenuItem } from "../components/ContextMenu";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { copyText } from "../lib/clipboard";
import { type FileItem } from "../lib/groups";
import { displayPath } from "../lib/pathText";
import { folderNameFromUrl, joinPath } from "../lib/settingsModel";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";
import type { useNetwork } from "./useNetwork";

/** What can be done with the submodules: open one in a tab, download, update, add, remove. */
export function useSubmodules(core: Core, dialogs: Dialogs, network: ReturnType<typeof useNetwork>["network"], onOpened: (info: RepoInfo) => void) {
  const t = useT();
  const { repo, run, submodules, setError, setInfo } = core;
  const { setConfirm, setMenu, setPrompt } = dialogs;
  const failWith = (e: unknown) => setError(describeError(e, t));
  const missing = submodules.filter((m) => m.state === "missing");

  const open = (m: Submodule) => void openRepository(joinPath(repo.root, m.path)).then(onOpened).catch(failWith);

  /** Leaving the commit a submodule is at is asked first: commits made there and on no branch are then hard to find. */
  const leaving = (m: Submodule, go: () => void) => {
    if (m.state !== "moved") return go();
    setConfirm({
      message: t("confirm.submoduleLeave", { path: displayPath(m.path), head: m.head?.slice(0, 7) ?? "" }),
      label: t("confirm.submoduleLeaveButton"),
      run: async () => go(),
    });
  };
  const update = (m: Submodule) => leaving(m, () => network(() => submoduleUpdate(repo.root, m.path), t("sm.updated")));
  const advance = (m: Submodule) => leaving(m, () => network(() => submoduleAdvance(repo.root, m.path), t("sm.advanced", { path: displayPath(m.path) })));

  /** Those never downloaded, one after the other: the others are not touched. */
  const downloadMissing = () =>
    network(async () => {
      for (const m of missing) await submoduleUpdate(repo.root, m.path);
    }, t("sm.updated"));

  const updateAll = () => {
    const go = () => network(() => submoduleUpdate(repo.root, null), t("sm.updated"));
    const moved = submodules.filter((m) => m.state === "moved");
    if (moved.length === 0) return go();
    setConfirm({
      message: t("confirm.submodulesLeave", { paths: moved.map((m) => displayPath(m.path)).join(", ") }),
      label: t("confirm.submoduleLeaveButton"),
      run: async () => go(),
    });
  };

  const askAdd = () =>
    setPrompt({
      title: t("dlg.addSubmodule"),
      label: t("clone.url"),
      extraText: { label: t("dlg.submodulePath") },
      okLabel: t("dlg.addSubmoduleButton"),
      run: async (url, path) => {
        const folder = path.trim() || folderNameFromUrl(url);
        network(() => submoduleAdd(repo.root, url, folder), t("sm.addedInfo", { path: folder }));
      },
    });

  const askRemove = (m: Submodule) =>
    setConfirm({
      message: t("confirm.submoduleRemove", { path: displayPath(m.path) }),
      label: t("confirm.submoduleRemoveButton"),
      run: () => run(() => submoduleRemove(repo.root, m.path)).then(() => undefined),
    });

  const menuOf = (path: string, x: number, y: number) => {
    const m = submodules.find((s) => s.path === path);
    if (!m) return;
    const off = m.state === "missing";
    const hint = t("sm.stateMissing");
    const copy = (text: string) => void copyText(text).then((ok) => ok && setInfo(t("menu.copied")));
    const items: MenuItem[] = [
      { label: t("sm.open"), disabled: off, hint, onClick: () => open(m) },
      { label: off ? t("sm.download") : t("sm.update"), separator: true, disabled: m.state === "conflict", hint: t("sm.stateConflict"), onClick: () => update(m) },
      { label: t("sm.advance"), disabled: m.state === "conflict", hint: t("sm.stateConflict"), onClick: () => advance(m) },
      { label: t("sm.sync"), onClick: () => void run(() => submoduleSync(repo.root, m.path)).then((ok) => ok && setInfo(t("sm.synced"))) },
      { label: t("menu.copyPath"), separator: true, onClick: () => copy(displayPath(m.path)) },
      { label: t("menu.copyAddress"), disabled: !m.url, onClick: () => copy(m.url) },
      { label: t("menu.showInFileManager"), onClick: () => showInFileManager(repo.root, m.path).catch(failWith) },
      { label: t("sm.remove"), separator: true, danger: true, onClick: () => askRemove(m) },
    ];
    setMenu({ x, y, items });
  };

  /** A double click: opens it, or downloads it if it is not here yet. */
  const activate = (path: string) => {
    const m = submodules.find((s) => s.path === path);
    if (m) (m.state === "missing" ? update : open)(m);
  };

  /** Discarding the change of a submodule takes it back to the commit recorded; what changed inside it is discarded in its own tab. */
  const discard = (item: FileItem) => {
    const m = submodules.find((s) => s.path === item.path);
    if (m?.state === "moved") update(m);
    else setError(t("err.submodule.discard", { detail: displayPath(item.path) }));
  };

  return { missing, downloadMissing, updateAll, askAdd, menuOf, activate, discard };
}
