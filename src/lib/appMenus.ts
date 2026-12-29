import type { Menu } from "../components/MenuBar";
import type { Translate } from "../i18n";
import { baseName, type Settings, type Theme } from "./settingsModel";
import { shortcut } from "./shortcuts";
import type { SidebarState } from "./sidebarModel";

/** One thing the repository in front can do: the menu shows it and runs it. */
export interface TabCommand {
  enabled: boolean;
  run: () => void;
}

/** What the tab in front offers to the menus; `null` when no repository is in front (the start page). */
export interface TabCommands {
  view: "changes" | "history" | "files" | "analysis";
  showChanges: TabCommand;
  showHistory: TabCommand;
  showFiles: TabCommand;
  showAnalysis: TabCommand;
  refresh: TabCommand;
  fetch: TabCommand;
  pull: TabCommand;
  push: TabCommand;
  newBranch: TabCommand;
  newTag: TabCommand;
  stash: TabCommand;
  addRemote: TabCommand;
  addSubmodule: TabCommand;
  /** Needs at least one submodule. */
  updateSubmodules: TabCommand;
  openTerminal: TabCommand;
  /** Needs an editor in the settings. */
  openEditor: TabCommand;
  reflog: TabCommand;
  repoIdentity: TabCommand;
}

/** What the menus need: the state they depend on and the actions they launch. */
export interface AppMenuInput {
  t: Translate;
  settings: Settings;
  sidebar: SidebarState;
  commands: TabCommands | null;
  /** A repository is in front (and not the start page): it can be closed. */
  hasTab: boolean;
  /** The window can be closed from here (not in the browser). */
  canQuit: boolean;
  onOpenRepo: () => void;
  onOpenRecent: (root: string) => void;
  onClone: () => void;
  onInit: () => void;
  onCloseTab: () => void;
  onHome: () => void;
  onSettingsDialog: () => void;
  onQuit: () => void;
  onAbout: () => void;
  onSidebar: (next: SidebarState) => void;
  onSettings: (next: Settings) => void;
}

/** The File, View, Repository and Help menus. */
export function buildMenus(o: AppMenuInput): Menu[] {
  const { t, settings, sidebar, commands } = o;
  const command = (name: Exclude<keyof TabCommands, "view">) => ({ disabled: !commands?.[name].enabled, onSelect: () => commands?.[name].run() });
  const setTheme = (theme: Theme) => o.onSettings({ ...settings, theme });
  const theme = (value: Theme, label: string) => ({ label, checked: settings.theme === value, onSelect: () => setTheme(value) });
  return [
    {
      label: t("menu.file"),
      items: [
        { label: t("menu.openRepo"), shortcut: shortcut("O"), onSelect: o.onOpenRepo },
        { label: t("home.clone"), shortcut: shortcut("O", { shift: true }), onSelect: o.onClone },
        { label: t("home.init"), shortcut: shortcut("N"), onSelect: o.onInit },
        {
          label: t("menu.recent"),
          disabled: settings.recent.length === 0,
          submenu: settings.recent.map((root) => ({ label: baseName(root), onSelect: () => o.onOpenRecent(root) })),
        },
        { label: t("menu.closeTab"), shortcut: shortcut("W"), separator: true, disabled: !o.hasTab, onSelect: o.onCloseTab },
        { label: t("menu.startPage"), onSelect: o.onHome },
        { label: t("menu.settings"), separator: true, onSelect: o.onSettingsDialog },
        ...(o.canQuit ? [{ label: t("menu.quit"), separator: true, onSelect: o.onQuit }] : []),
      ],
    },
    {
      label: t("menu.view"),
      items: [
        { label: t("tab.history"), checked: commands?.view === "history", ...command("showHistory") },
        { label: t("tab.changes"), checked: commands?.view === "changes", ...command("showChanges") },
        { label: t("tab.files"), checked: commands?.view === "files", ...command("showFiles") },
        { label: t("analysis.title"), checked: commands?.view === "analysis", ...command("showAnalysis") },
        { label: t("sidebar.label"), shortcut: shortcut("B"), separator: true, checked: sidebar.open, onSelect: () => o.onSidebar({ ...sidebar, open: !sidebar.open }) },
        {
          label: t("settings.theme"),
          separator: true,
          submenu: [theme("auto", t("settings.auto")), theme("light", t("settings.light")), theme("dark", t("settings.dark"))],
        },
        { label: t("tb.refresh"), shortcut: "F5", separator: true, ...command("refresh") },
      ],
    },
    {
      label: t("menu.repository"),
      items: [
        { label: t("tb.fetch"), ...command("fetch") },
        { label: t("tb.pull"), ...command("pull") },
        { label: t("tb.push"), ...command("push") },
        { label: t("sb.addBranch"), separator: true, ...command("newBranch") },
        { label: t("sb.addTag"), ...command("newTag") },
        { label: t("sb.addStash"), ...command("stash") },
        { label: t("sb.addRemote"), separator: true, ...command("addRemote") },
        { label: t("menu.addSubmodule"), ...command("addSubmodule") },
        { label: t("menu.updateSubmodules"), ...command("updateSubmodules") },
        { label: t("menu.openTerminalRepo"), separator: true, ...command("openTerminal") },
        { label: t("menu.openEditorRepo"), ...command("openEditor") },
        { label: t("menu.reflog"), separator: true, ...command("reflog") },
        { label: t("menu.repoIdentity"), ...command("repoIdentity") },
      ],
    },
    {
      label: t("menu.help"),
      items: [{ label: t("about.title"), onSelect: o.onAbout }],
    },
  ];
}
