import { type Operation, type RefList, type Remote, type RepoInfo, type Status, type Submodule, fileDiff, gitStatus, inTauri, onRepoChanged, operationState, refsList, remotesList, submodulesList, unwatchRepository, watchRepository } from "../api";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { type FileItem, groupStatus, reselect } from "../lib/groups";
import { type DiffState } from "../layout/DiffPane";
import { useDiffView } from "../layout/DiffViewContext";

/** One open repository (one tab) and what is known of it: status, refs, remotes, the operation waiting on conflicts,
 * the selected file and its diff. It looks again after every change and when the files change under our feet. */
export function useRepository({ repo, active, reloadKey }: { repo: RepoInfo; active: boolean; reloadKey: string | null }) {
  const t = useT();
  const { ignoreSpace } = useDiffView();
  const [status, setStatus] = useState<Status | null>(null);
  const [refs, setRefs] = useState<RefList | null>(null);
  const [remotes, setRemotes] = useState<Remote[]>([]);
  const [submodules, setSubmodules] = useState<Submodule[]>([]);
  // A merge, rebase, cherry-pick or revert that stopped on conflicts.
  const [operation, setOperation] = useState<Operation | null>(null);
  const [selected, setSelected] = useState<FileItem | null>(null);
  const [diff, setDiff] = useState<DiffState>({ kind: "none" });
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Asking explicitly (F5, the button) also reads the history again.
  const [tick, setTick] = useState(0);

  // Only the answer to the latest request counts: a slow diff of a file we already left must not overwrite the current one.
  const diffRequest = useRef(0);
  const selectedRef = useRef<FileItem | null>(null);

  const groups = useMemo(() => (status ? groupStatus(status) : []), [status]);

  const loadDiff = useCallback(
    async (root: string, item: FileItem | null) => {
      const request = ++diffRequest.current;
      // A file in conflict has no diff: its blocks are resolved in the conflict pane.
      if (!item || item.conflict) {
        setDiff({ kind: "none" });
        return;
      }
      // On a refresh of the same file the old diff stays until the new one arrives: no flash.
      setDiff((d) => (d.kind === "ready" && d.path === item.path && d.area === item.area ? d : { kind: "loading" }));
      try {
        const result = await fileDiff(root, item.path, item.area);
        if (request === diffRequest.current) setDiff({ kind: "ready", path: item.path, area: item.area, diff: result });
      } catch (e) {
        if (request === diffRequest.current) setDiff({ kind: "error", message: describeError(e, t) });
      }
    },
    [t],
  );

  const refresh = useCallback(
    async (root: string, keepError = false) => {
      try {
        const [next, nextRefs, nextRemotes, nextOp, nextSubmodules] = await Promise.all([
          gitStatus(root),
          refsList(root),
          remotesList(root),
          operationState(root),
          // A `.gitmodules` that git cannot read (a conflict in it) must not hide the rest of the repository.
          submodulesList(root).catch(() => []),
        ]);
        setStatus(next);
        setOperation(nextOp);
        setRefs(nextRefs);
        setRemotes(nextRemotes);
        setSubmodules(nextSubmodules);
        // After a failed operation the message stays, though the lists are refreshed.
        if (!keepError) setError(null);
        const item = reselect(groupStatus(next), selectedRef.current);
        selectedRef.current = item;
        setSelected(item);
        await loadDiff(root, item);
      } catch (e) {
        setError(describeError(e, t));
      }
    },
    [loadDiff, t],
  );

  /** Runs one change of the repository, then looks again. One at a time; an error shows in the banner. */
  const run = useCallback(
    async (job: () => Promise<void>): Promise<boolean> => {
      setBusy(true);
      setInfo(null);
      try {
        await job();
        await refresh(repo.root);
        return true;
      } catch (e) {
        setError(describeError(e, t));
        // The files may have changed under the user's hands: show what is true now.
        await refresh(repo.root, true).catch(() => {});
        return false;
      } finally {
        setBusy(false);
      }
    },
    [repo, refresh, t],
  );

  const select = useCallback(
    (item: FileItem) => {
      selectedRef.current = item;
      setSelected(item);
      void loadDiff(repo.root, item);
    },
    [repo, loadDiff],
  );

  // The same file with other rules for the spaces is another diff.
  const spaceSeen = useRef(ignoreSpace);
  useEffect(() => {
    if (spaceSeen.current === ignoreSpace) return;
    spaceSeen.current = ignoreSpace;
    void loadDiff(repo.root, selectedRef.current);
  }, [ignoreSpace, repo, loadDiff]);

  // The files change under our feet (an editor, another tool): the watcher tells us (grouped, `.git` noise filtered);
  // focus and F5 stay as a safety net, for what the watcher cannot see (network drives, a full inotify limit).
  useEffect(() => {
    if (!inTauri()) return;
    let stopped = false;
    let unlisten: (() => void) | undefined;
    void (async () => {
      const un = await onRepoChanged((root) => {
        if (root === repo.root) void refresh(root);
      });
      if (stopped) return un();
      unlisten = un;
      // If it fails, focus and F5 still work: not worth interrupting the user.
      await watchRepository(repo.root).catch(() => {});
    })();
    return () => {
      stopped = true;
      unlisten?.();
      void unwatchRepository(repo.root).catch(() => {});
    };
  }, [repo, refresh]);

  // The first look, when the tab opens; and again when the git program changes in the settings.
  useEffect(() => {
    void refresh(repo.root);
  }, [repo.root, reloadKey, refresh]);

  useEffect(() => {
    const again = () => void refresh(repo.root);
    const onKey = (e: KeyboardEvent) => {
      // Only the tab in front answers F5.
      if (e.key === "F5" && active) {
        e.preventDefault();
        setTick((n) => n + 1);
        again();
      }
    };
    window.addEventListener("focus", again);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("focus", again);
      window.removeEventListener("keydown", onKey);
    };
  }, [repo, active, refresh]);

  return { repo, status, refs, remotes, submodules, operation, selected, diff, error, setError, info, setInfo, busy, groups, tick, setTick, run, refresh, select };
}

export type Core = ReturnType<typeof useRepository>;
