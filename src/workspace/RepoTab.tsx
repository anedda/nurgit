import { useEffect, useState, type MutableRefObject } from "react";
import { ChangesIcon, FolderIcon, HistoryIcon } from "../components/Icons";
import { cancelNetwork, lastCommitMessage, recentCommitMessages, type RepoInfo } from "../api";
import { useT } from "../i18n/context";
import ChangesView from "../layout/ChangesView";
import ConflictPane from "../layout/ConflictPane";
import FilesView from "../layout/FilesView";
import HistoryView from "../layout/HistoryView";
import OperationBar from "../layout/OperationBar";
import AnalysisView from "../layout/AnalysisView";
import Banner from "../components/Banner";
import ActivityRail from "../layout/ActivityRail";
import Sidebar from "../layout/Sidebar";
import GitActivity from "../layout/GitActivity";
import Toolbar, { type BranchState } from "../layout/Toolbar";
import { describeError } from "../i18n";
import { copyText } from "../lib/clipboard";
import type { TabCommands } from "../lib/appMenus";
import { editor, loadSidebarFolders, saveSidebarFolders } from "../settings";
import type { SidebarMode, SidebarState } from "../lib/sidebarModel";
import { buildSections, historyKey, refOid } from "./sections";
import TabDialogs from "./TabDialogs";
import { useChangeActions } from "./useChangeActions";
import { useDialogs } from "./useDialogs";
import { useMenus } from "./useMenus";
import { useSubmodules } from "./useSubmodules";
import { useNetwork } from "./useNetwork";
import { useOperations } from "./useOperations";
import { useRefActions } from "./useRefActions";
import { useRepository } from "./useRepository";

interface Props {
  repo: RepoInfo;
  /** The tab in front. A tab behind stays alive (its lists, its running fetch) but is not shown. */
  active: boolean;
  /** Changes when the git program changes in the settings: everything is read again. */
  reloadKey: string | null;
  /** Open or closed and how wide: the same for every tab. */
  sidebar: SidebarState;
  onSidebar: (next: SidebarState, persist: boolean) => void;
  /** A repository was opened from this one (a submodule): show it in its tab. */
  onOpened: (info: RepoInfo) => void;
  /** Where the tab in front tells the menus what it can do. */
  commands: MutableRefObject<TabCommands | null>;
}

/** One open repository: toolbar, sidebar, changes and history, with its own state and its own questions. */
export default function RepoTab({ repo: info, active, reloadKey, sidebar, onSidebar, onOpened, commands }: Props) {
  const t = useT();
  const dialogs = useDialogs();
  const [view, setViewOnly] = useState<"changes" | "history" | "files">("history");
  // What the sidebar is for: the references, or the analysis (which takes the place of the views).
  const [panel, setPanel] = useState<SidebarMode>("refs");
  // The list of the last git commands, under the toolbar.
  const [gitLog, setGitLog] = useState(false);
  const analysis = panel === "analysis";
  // A month chosen in the analysis: the history shows its commits (`n` tells a new choice from the same one again).
  const [period, setPeriod] = useState<{ month: string; n: number } | null>(null);
  // A commit chosen in the analysis: the history selects it.
  const [focus, setFocus] = useState<{ oid: string; n: number } | null>(null);
  const setView = (next: "changes" | "history" | "files") => {
    setPanel("refs");
    setViewOnly(next);
  };
  // The folders of the sidebar opened or closed by hand: here and not in the sidebar, which closes with Ctrl+B, and kept
  // for this repository between two runs of the app.
  const [folders, setFolders] = useState<ReadonlyMap<string, boolean>>(() => loadSidebarFolders(info.root));
  const changeFolders = (next: ReadonlyMap<string, boolean>) => {
    setFolders(next);
    saveSidebarFolders(info.root, next);
  };
  const core = useRepository({ repo: info, active, reloadKey });
  const ops = useOperations(core, dialogs, setView);
  const net = useNetwork(core, dialogs, ops.afterOutcome);
  const subs = useSubmodules(core, dialogs, net.network, onOpened);
  // The note about the submodules that were never downloaded was closed: not said again in this tab.
  const [submodulesSeen, setSubmodulesSeen] = useState(false);
  // After a switch of branch the history goes to the commit that is HEAD now (`n` tells a new ask from the same one again).
  const goTo = (oid: string) => setFocus((f) => ({ oid, n: (f?.n ?? 0) + 1 }));
  const refActions = useRefActions(core, dialogs, goTo);
  const changes = useChangeActions(core, dialogs);
  const menus = useMenus(core, dialogs, { ...ops, ...net, ...refActions, goTo });

  const { repo, status, refs, remotes, operation, selected, diff, error, info: notice, busy, groups, tick, setTick, run, refresh } = core;
  // A file that is staged and also changed again is one file.
  const changedFiles = new Set(groups.flatMap((g) => g.files.map((f) => f.path))).size;

  // A click on a branch (or a tag...) of the sidebar selects, in the history, the commit it points to.
  const selectRef = (section: string, id: string) => {
    const oid = refOid(refs, section, id);
    if (oid && view === "history" && !analysis) setFocus((f) => ({ oid, n: (f?.n ?? 0) + 1 }));
  };

  const b = status?.branch;
  const branch: BranchState | null = b
    ? { name: b.head, detached: b.detached, ahead: b.ahead, behind: b.behind, shortOid: b.oid ? b.oid.slice(0, 7) : null, upstream: b.upstream }
    : null;

  // The menus ask the tab in front what it can do. Fetch, pull and push follow the toolbar: a remote, and none running.
  const networkOn = remotes.length > 0 && !net.netBusy;
  useEffect(() => {
    const mine: TabCommands = {
      view: analysis ? "analysis" : view,
      showAnalysis: { enabled: true, run: () => setPanel("analysis") },
      showChanges: { enabled: true, run: () => setView("changes") },
      showHistory: { enabled: true, run: () => setView("history") },
      showFiles: { enabled: true, run: () => setView("files") },
      refresh: {
        enabled: true,
        run: () => {
          setTick((n) => n + 1);
          void refresh(repo.root);
        },
      },
      fetch: { enabled: networkOn, run: net.doFetch },
      pull: { enabled: networkOn, run: net.doPull },
      push: { enabled: networkOn, run: net.doPush },
      newBranch: { enabled: true, run: () => refActions.askNewBranch(null) },
      newTag: { enabled: true, run: () => refActions.askNewTag(null) },
      stash: { enabled: true, run: refActions.askStash },
      addRemote: { enabled: true, run: net.askAddRemote },
      addSubmodule: { enabled: !busy && !net.netBusy, run: subs.askAdd },
      updateSubmodules: { enabled: core.submodules.length > 0 && !busy && !net.netBusy, run: subs.updateAll },
      openTerminal: { enabled: true, run: () => menus.openTerminalAt("") },
      openEditor: { enabled: editor() !== null, run: () => menus.openEditorAt("") },
      reflog: { enabled: true, run: () => dialogs.setReflogOf(repo.root) },
      repoIdentity: { enabled: true, run: () => dialogs.setIdentityOf(repo.root) },
    };
    if (active) commands.current = mine;
    // Gone to the back, closed, or a new render: the menus keep only what the tab in front wrote last.
    return () => {
      if (commands.current === mine) commands.current = null;
    };
  });

  return (
    <div className="tabpane" hidden={!active}>
      <div className="workspace repo">
        <ActivityRail mode={panel} onMode={setPanel} />
        <div className="wscol">
        {!analysis && <Toolbar
          branch={branch}
          actionsEnabled={false}
          onStash={refActions.askStash}
          onBranch={() => refActions.askNewBranch(null)}
          onBranchMenu={menus.branchMenu}
          onFetch={net.doFetch}
          onPull={net.doPull}
          onPush={net.doPush}
          pushTitle={net.pushTitle}
          onPushMenu={menus.pushMenu}
          hasRemote={remotes.length > 0}
          networkBusy={net.netBusy}
          onCancelNetwork={() => void cancelNetwork(repo.root).catch(() => {})}
          onTerminal={() => menus.openTerminalAt("")}
          onGitLog={() => setGitLog((open) => !open)}
          onRefresh={() => {
            setTick((n) => n + 1);
            void refresh(repo.root);
          }}
        />}
        <div className="mainrow">
          {sidebar.open && !analysis && <Sidebar sections={buildSections(refs, t, remotes, core.submodules, status)} state={sidebar} onChange={onSidebar} folders={folders} onFolders={changeFolders} onSelect={selectRef} onActivate={(section, id) => (section === "submodules" ? subs.activate(id) : menus.sidebarActivate(section, id))} onContext={(section, id, x, y) => (section === "submodules" ? subs.menuOf(id, x, y) : menus.sidebarMenu(section, id, x, y))} onFolderContext={menus.sidebarFolderMenu} onEmptyAction={menus.sidebarEmptyAction} />}
          <div className="content">
            {analysis && (
              <AnalysisView
                repo={repo.root}
                branches={(refs?.branches ?? []).map((b) => b.name)}
                current={refs?.head ?? null}
                refreshKey={historyKey(status, refs, tick)}
                onFile={menus.askFileHistory}
                onCommit={(oid) => {
                  setFocus((f) => ({ oid, n: (f?.n ?? 0) + 1 }));
                  setView("history");
                }}
                onMonth={(month) => {
                  setPeriod((p) => ({ month, n: (p?.n ?? 0) + 1 }));
                  setView("history");
                }}
              />
            )}
            <div className="viewtabs" role="tablist" style={analysis ? { display: "none" } : undefined}>
              <button type="button" role="tab" aria-selected={view === "history"} className={view === "history" ? "active" : undefined} onClick={() => setView("history")}>
                <HistoryIcon />
                {t("tab.history")}
              </button>
              <button type="button" role="tab" aria-selected={view === "changes"} className={view === "changes" ? "active" : undefined} onClick={() => setView("changes")}>
                <ChangesIcon />
                {t("tab.changes")}
                {changedFiles > 0 && <span className="count attention" title={t("tab.changesCount", { count: changedFiles })}>{changedFiles}</span>}
              </button>
              <button type="button" role="tab" aria-selected={view === "files"} className={view === "files" ? "active" : undefined} onClick={() => setView("files")}>
                <FolderIcon />
                {t("tab.files")}
              </button>
            </div>
            {operation && (
              <OperationBar
                operation={operation}
                conflicts={groups.find((g) => g.key === "conflicts")?.files.length ?? 0}
                busy={busy}
                onContinue={ops.continueOperation}
                onSkip={ops.skipStep}
                onAbort={ops.askAbort}
              />
            )}
            {error && <Banner kind="error" onClose={() => core.setError(null)}>{error}</Banner>}
            {notice && !error && <Banner kind="info" onClose={() => core.setInfo(null)}>{notice}</Banner>}
            {subs.missing.length > 0 && !submodulesSeen && !net.netBusy && (
              <Banner kind="info" onClose={() => setSubmodulesSeen(true)}>
                {t("sm.missingBanner", { count: subs.missing.length })}
                <button type="button" className="link" onClick={subs.downloadMissing}>{t("sm.download")}</button>
              </Banner>
            )}
            <div className="viewbox" hidden={analysis || view !== "changes"}>
              <ChangesView
                groups={groups}
                selectedKey={selected?.key ?? null}
                onSelect={core.select}
                diff={diff}
                busy={busy}
                onStage={changes.stage}
                onUnstage={changes.unstage}
                onUnstageAll={changes.unstageEverything}
                onDiscard={(f) => (f.submodule ? subs.discard(f) : changes.askToDiscard(f))}
                onFileMenu={(f, x, y) => f.submodule && core.submodules.some((m) => m.path === f.path) ? subs.menuOf(f.path, x, y) : menus.fileMenu(f.path, x, y, f.untracked || f.conflict ? undefined : { area: f.area }, { untracked: f.untracked, gone: f.letter === "D" })}
                onRowsAction={changes.onRowsAction}
                hasStaged={groups.some((g) => g.key === "staged")}
                onCommit={changes.doCommit}
                loadLastMessage={() => lastCommitMessage(repo.root)}
                loadRecentMessages={() =>
                  recentCommitMessages(repo.root).catch((e) => {
                    core.setError(describeError(e, t));
                    return null;
                  })
                }
                conflictPane={
                  selected?.conflict ? (
                    <ConflictPane
                      key={selected.path}
                      repo={repo.root}
                      path={selected.path}
                      kind={status?.entries.find((e) => e.path === selected.path)?.conflict ?? "bothModified"}
                      operation={operation?.kind ?? null}
                      run={run}
                    />
                  ) : undefined
                }
              />
            </div>
            <FilesView repo={repo.root} status={status} visible={active && !analysis && view === "files"} onMenu={(p, x, y, folder, mark) => menus.fileMenu(p, x, y, undefined, { folder, untracked: mark === "?", gone: mark === "D" })} />
            <HistoryView repo={repo.root} period={period} focus={focus} refreshKey={historyKey(status, refs, tick)} visible={active && !analysis && view === "history"} onCommitMenu={menus.commitMenu} onRangeMenu={menus.rangeMenu} onFileMenu={(p, oid, x, y, deleted) => menus.fileMenu(p, x, y, { oid }, { deleted })} onTreeMenu={menus.commitTreeMenu} />
          </div>
        </div>
        </div>
        <GitActivity
          root={repo.root}
          historyOpen={gitLog}
          onHistoryOpen={setGitLog}
          onCopy={(text) => void copyText(text).then((ok) => ok && core.setInfo(t("menu.copied")))}
          onCancel={() => void cancelNetwork(repo.root).catch(() => {})}
        />
        <TabDialogs dialogs={dialogs} repoName={repo.name} onCommitMenu={(oid, x, y, done) => menus.commitMenu({ oid }, x, y, done)} />
      </div>
    </div>
  );
}
