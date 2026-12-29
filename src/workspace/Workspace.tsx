import { useEffect, useRef, useState } from "react";
import { windowCommand } from "../api";
import Banner from "../components/Banner";
import TitleBar from "../components/TitleBar";
import { describeError } from "../i18n";
import { configProblem, onConfigProblem } from "../lib/configStore";
import { DiffViewContext } from "../layout/DiffViewContext";
import TabBar from "../layout/TabBar";
import { buildMenus, type TabCommands } from "../lib/appMenus";
import { useT } from "../i18n/context";
import { recentTimes, removeRecent, type Settings } from "../lib/settingsModel";
import AppDialogs from "./AppDialogs";
import Home from "./Home";
import RepoTab from "./RepoTab";
import { useAppDialogs } from "./useAppDialogs";
import { useSidebar } from "./useSidebar";
import { useTabs } from "./useTabs";

/**
 * The window: a tab for each open repository, or the start page. Every tab keeps its own state (`RepoTab`);
 * what belongs to the whole window (opening, closing, passwords, settings) is here.
 */
export default function Workspace({ settings, onSettings, customTitleBar }: { settings: Settings; onSettings: (next: Settings) => void; customTitleBar: boolean }) {
  const t = useT();
  // A file of `~/.nurgit` that cannot be read or written: said once, until it changes or goes away.
  const [problem, setProblem] = useState<unknown>(configProblem);
  useEffect(() => onConfigProblem(setProblem), []);
  const app = useAppDialogs();
  const nav = useTabs({ settings, onSettings });
  const onStartPage = nav.active === null;
  const { sidebar, change: changeSidebar, toggle: toggleSidebar } = useSidebar(!onStartPage);
  // What the repository in front can do (it writes here), read when a menu opens.
  const commands = useRef<TabCommands | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      // With a dialog open the keys belong to the dialog.
      if (document.querySelector('[role="dialog"], [role="alertdialog"]')) return;
      const key = e.key.toLowerCase();
      if (e.shiftKey) {
        if (key === "o") app.setDialog("clone");
        else return;
      } else if (key === "o") void nav.openFolder();
      else if (key === "n") void nav.initFolder();
      else if (key === "w" && nav.active !== null) nav.closeTab(nav.active);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const menus = () =>
    buildMenus({
      t,
      settings,
      sidebar,
      commands: onStartPage ? null : commands.current,
      hasTab: !onStartPage,
      canQuit: customTitleBar,
      onOpenRepo: () => void nav.openFolder(),
      onOpenRecent: (root) => void nav.openPath(root),
      onClone: () => app.setDialog("clone"),
      onInit: () => void nav.initFolder(),
      onCloseTab: () => nav.active !== null && nav.closeTab(nav.active),
      onHome: nav.goHome,
      onSettingsDialog: () => app.setDialog("settings"),
      onQuit: () => void windowCommand("close"),
      onAbout: () => app.setDialog("about"),
      onSidebar: (next) => changeSidebar(next, true),
      onSettings,
    });

  return (
    <DiffViewContext.Provider
      value={{
        view: settings.diffView,
        setView: (diffView) => onSettings({ ...settings, diffView }),
        ignoreSpace: settings.diffIgnoreSpace,
        setIgnoreSpace: (diffIgnoreSpace) => onSettings({ ...settings, diffIgnoreSpace }),
        wrap: settings.diffWrap,
        setWrap: (diffWrap) => onSettings({ ...settings, diffWrap }),
        context: settings.diffContext,
        setContext: (diffContext) => onSettings({ ...settings, diffContext }),
      }}
    >
      <TitleBar menus={menus} title={nav.active !== null ? `${nav.tabs[nav.active].name} — NurGit` : "NurGit"} custom={customTitleBar} />
      <TabBar
        tabs={nav.tabs.map((r) => ({ name: r.name, path: r.root }))}
        active={nav.active}
        onSelect={nav.activate}
        onClose={nav.closeTab}
        onMove={nav.move}
        onOpenRepo={() => void nav.openFolder()}
        onHome={nav.goHome}
        onSettings={() => app.setDialog("settings")}
        sidebarOpen={sidebar.open}
        onToggleSidebar={onStartPage ? undefined : toggleSidebar}
      />
      {problem !== null && <Banner kind="error" onClose={() => setProblem(null)}>{describeError(problem, t)}</Banner>}
      {nav.tabs.map((repo) => (
        <RepoTab key={repo.root} repo={repo} active={nav.tabs[nav.active ?? -1] === repo} reloadKey={settings.gitPath} sidebar={sidebar} onSidebar={changeSidebar} onOpened={nav.show} commands={commands} />
      ))}
      {onStartPage && (
        <Home
          onOpen={() => void nav.openFolder()}
          onOpenRecent={(root) => void nav.openPath(root)}
          onForget={(root) => {
            const recent = removeRecent(settings.recent, root);
            onSettings({ ...settings, recent, recentAt: recentTimes(settings.recentAt, recent, "", 0) });
          }}
          onClearRecent={() => onSettings({ ...settings, recent: [], recentAt: {} })}
          onClone={() => app.setDialog("clone")}
          onInit={() => void nav.initFolder()}
          onSettings={() => app.setDialog("settings")}
          onAbout={() => app.setDialog("about")}
          recent={settings.recent}
          recentAt={settings.recentAt}
          openRoots={nav.tabs.map((r) => r.root)}
          error={nav.error}
          gitKey={settings.gitPath}
        />
      )}
      <AppDialogs
        app={app}
        settings={settings}
        onSaveSettings={onSettings}
        onCloned={nav.show}
        confirm={nav.confirm}
        onConfirmDone={() => nav.setConfirm(null)}
      />
    </DiffViewContext.Provider>
  );
}
