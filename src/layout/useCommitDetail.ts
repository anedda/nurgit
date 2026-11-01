import { useEffect, useRef, useState } from "react";
import { blame, commitDetail, commitFileDiff, type CommitDetail, type CommitFile } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { type BlameState } from "./BlameView";
import { type DetailTab } from "./CommitDetailPanel";
import { useDiffView } from "./DiffViewContext";
import { type DiffState } from "./DiffPane";

/**
 * What the panel under the list shows of the selected commit: its detail, the file chosen in it and the diff of that file,
 * and, while the Blame tab is in front, the blame. `selected` is the commit chosen in the list (`null`: none).
 */
export function useCommitDetail(repo: string, selected: { index: number; oid: string } | null, tab: DetailTab) {
  const t = useT();
  const { ignoreSpace } = useDiffView();
  const [detail, setDetail] = useState<CommitDetail | null>(null);
  const [file, setFile] = useState<CommitFile | null>(null);
  const [diff, setDiff] = useState<DiffState>({ kind: "none" });
  const [blameState, setBlameState] = useState<BlameState>({ kind: "none" });
  // The effect that reads the detail looks at the tab only when it runs, not each time the tab changes.
  const tabRef = useRef(tab);
  tabRef.current = tab;

  // The detail of the selected commit, and its first file.
  useEffect(() => {
    if (!selected) {
      setDetail(null);
      setFile(null);
      setDiff({ kind: "none" });
      return;
    }
    let stale = false;
    void (async () => {
      try {
        const d = await commitDetail(repo, selected.oid);
        if (stale) return;
        setDetail(d);
        // In the Blame tab the file stays the same one from commit to commit, when the commit has it.
        setFile((prev) => (tabRef.current === "blame" ? d.files.find((f) => f.path === prev?.path) : undefined) ?? d.files[0] ?? null);
      } catch (e) {
        if (!stale) setDiff({ kind: "error", message: describeError(e, t) });
      }
    })();
    return () => {
      stale = true;
    };
  }, [repo, selected, t]);

  // The diff of the chosen file, when the Changes tab is in front.
  useEffect(() => {
    if (!detail || !file) {
      setDiff({ kind: "none" });
      return;
    }
    // Only the Changes tab shows the diff: with another tab in front it is not asked for (it is when that tab comes).
    if (tab !== "changes") return;
    let stale = false;
    setDiff((d) => (d.kind === "ready" ? d : { kind: "loading" }));
    commitFileDiff(repo, detail.oid, file.path, file.origPath)
      .then((result) => !stale && setDiff({ kind: "ready", path: file.path, area: "unstaged", diff: result }))
      .catch((e) => !stale && setDiff({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, detail, file, tab, ignoreSpace, t]);

  // The blame of the chosen file, while the Blame tab is shown.
  useEffect(() => {
    if (tab !== "blame" || !detail) return;
    if (!file) {
      setBlameState({ kind: "none" });
      return;
    }
    if (file.status === "D") {
      setBlameState({ kind: "deleted" });
      return;
    }
    let stale = false;
    setBlameState({ kind: "loading" });
    blame(repo, detail.oid, file.path)
      .then((result) => !stale && setBlameState({ kind: "ready", path: file.path, blame: result }))
      .catch((e) => !stale && setBlameState({ kind: "error", message: describeError(e, t) }));
    return () => {
      stale = true;
    };
  }, [repo, detail, file, tab, t]);

  return { detail, file, setFile, diff, blameState };
}
