import { type LineAction, applyRows, commit, discardFiles, stageFiles, unstageAll, unstageFiles } from "../api";
import { useT } from "../i18n/context";
import { type FileItem } from "../lib/groups";
import { displayPath } from "../lib/pathText";
import { type Core } from "./useRepository";
import { type Dialogs } from "./useDialogs";

/** Staging, unstaging, discarding (whole files or rows) and committing. */
export function useChangeActions(core: Core, dialogs: Dialogs) {
  const t = useT();
  const { repo, run, selected, setInfo } = core;
  const { setConfirm } = dialogs;
  const withOrig = (items: FileItem[]) => items.flatMap((f) => (f.origPath ? [f.path, f.origPath] : [f.path]));

  const stage = (items: FileItem[]) => repo && void run(() => stageFiles(repo.root, items.map((f) => f.path)));
  const unstage = (items: FileItem[]) => repo && void run(() => unstageFiles(repo.root, withOrig(items)));
  const unstageEverything = () => repo && void run(() => unstageAll(repo.root));

  const askToDiscard = (item: FileItem) => {
    if (!repo) return;
    const path = displayPath(item.path);
    setConfirm({
      message: item.untracked ? t("confirm.deleteFile", { path }) : t("confirm.discardFile", { path }),
      label: item.untracked ? t("confirm.deleteButton") : t("confirm.discardButton"),
      run: () => run(() => discardFiles(repo.root, [item.path])).then(() => undefined),
    });
  };

  const onRowsAction = (action: LineAction, rows: number[], token: string) => {
    if (!repo || !selected) return;
    const path = selected.path;
    const go = () => run(() => applyRows(repo.root, path, action, rows, token)).then(() => undefined);
    if (action !== "discard") return void go();
    setConfirm({
      message: t("confirm.discardRows", { count: rows.length, path: displayPath(path) }),
      label: t("confirm.discardButton"),
      run: go,
    });
  };

  const doCommit = async (message: string, amend: boolean): Promise<boolean> => {
    if (!repo) return false;
    let done = false;
    const ok = await run(async () => {
      const result = await commit(repo.root, message, amend);
      done = true;
      setInfo(t("ch.committed", { oid: result.oid, summary: result.summary }));
    });
    return ok && done;
  };

  return { stage, unstage, unstageEverything, askToDiscard, onRowsAction, doCommit };
}
