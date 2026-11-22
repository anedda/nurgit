import { useMemo } from "react";
import { repoFile, repoFiles, showInFileManager, type Status } from "../api";
import { fileMarks } from "../lib/fileTree";
import FilesBrowser from "./FilesBrowser";

/** The files of the working tree as a tree of folders, with the state of each, and the text of the one chosen. */
export default function FilesView({ repo, status, visible, onMenu }: { repo: string; status: Status | null; visible: boolean; onMenu: (path: string, x: number, y: number, folder: boolean, mark: string | undefined) => void }) {
  // A new state of the repository is a new source: the list is read again, and so is the file that is open.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const source = useMemo(() => ({ load: () => repoFiles(repo), read: (path: string) => repoFile(repo, path) }), [repo, status]);
  const marks = useMemo(() => fileMarks(status?.entries ?? []), [status]);
  return <FilesBrowser source={source} marks={marks} dates visible={visible} onMenu={onMenu} onReveal={(path) => showInFileManager(repo, path)} />;
}
