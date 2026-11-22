import { useMemo } from "react";
import { commitFile, commitFiles, type CommitFile } from "../api";
import { commitMarks } from "../lib/fileTree";
import FilesBrowser, { type BrowserState } from "./FilesBrowser";

/** The files of a commit as Git has them, with a mark on the ones that commit changed. */
export default function CommitFiles({ repo, oid, files, visible, state, onMenu }: {
  repo: string;
  oid: string;
  /** What the commit changed. */
  files: readonly CommitFile[];
  visible: boolean;
  /** The tree as the user left it: it stays when another commit is chosen. */
  state: BrowserState;
  onMenu: (path: string, oid: string, x: number, y: number, folder: boolean) => void;
}) {
  const source = useMemo(() => ({ load: () => commitFiles(repo, oid), read: (path: string) => commitFile(repo, oid, path) }), [repo, oid]);
  const marks = useMemo(() => commitMarks(files), [files]);
  return <FilesBrowser source={source} marks={marks} dates={false} canFilterMarked visible={visible} state={state} onMenu={(path, x, y, folder) => onMenu(path, oid, x, y, folder)} />;
}
