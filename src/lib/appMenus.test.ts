import { describe, expect, it, vi } from "vitest";
import type { MenuItem } from "../components/MenuBar";
import { buildMenus, type AppMenuInput, type TabCommand, type TabCommands } from "./appMenus";
import { DEFAULT_SETTINGS } from "./settingsModel";
import { DEFAULT_SIDEBAR } from "./sidebarModel";

const cmd = (enabled = true): TabCommand => ({ enabled, run: vi.fn() });
const commands = (over: Partial<TabCommands> = {}): TabCommands => ({
  view: "changes",
  showChanges: cmd(),
  showHistory: cmd(),
  showAnalysis: cmd(),
  showFiles: cmd(),
  refresh: cmd(),
  fetch: cmd(),
  pull: cmd(),
  push: cmd(),
  newBranch: cmd(),
  newTag: cmd(),
  stash: cmd(),
  addRemote: cmd(),
  addSubmodule: cmd(),
  updateSubmodules: cmd(),
  openTerminal: cmd(),
  openEditor: cmd(),
  reflog: cmd(),
  repoIdentity: cmd(),
  ...over,
});

function input(over: Partial<AppMenuInput> = {}): AppMenuInput {
  return {
    t: (key: string) => key,
    settings: DEFAULT_SETTINGS,
    sidebar: DEFAULT_SIDEBAR,
    commands: commands(),
    hasTab: true,
    canQuit: true,
    onOpenRepo: vi.fn(),
    onOpenRecent: vi.fn(),
    onClone: vi.fn(),
    onInit: vi.fn(),
    onCloseTab: vi.fn(),
    onHome: vi.fn(),
    onSettingsDialog: vi.fn(),
    onQuit: vi.fn(),
    onAbout: vi.fn(),
    onSidebar: vi.fn(),
    onSettings: vi.fn(),
    ...over,
  } as AppMenuInput;
}

const find = (menus: ReturnType<typeof buildMenus>, menu: string, label: string): MenuItem => {
  const item = menus.find((m) => m.label === menu)?.items.find((i) => i.label === label);
  if (!item) throw new Error(`${menu} / ${label}`);
  return item;
};

describe("buildMenus", () => {
  it("has File, View, Repository and Help", () => {
    expect(buildMenus(input()).map((m) => m.label)).toEqual(["menu.file", "menu.view", "menu.repository", "menu.help"]);
  });

  it("turns the repository commands off on the start page", () => {
    const menus = buildMenus(input({ commands: null, hasTab: false }));
    for (const label of ["tb.fetch", "tb.pull", "tb.push", "sb.addBranch", "sb.addTag", "sb.addStash", "sb.addRemote", "menu.openTerminalRepo", "menu.openEditorRepo", "menu.reflog"]) expect(find(menus, "menu.repository", label).disabled).toBe(true);
    expect(find(menus, "menu.view", "tab.history").disabled).toBe(true);
    expect(find(menus, "menu.view", "tab.files").disabled).toBe(true);
    expect(find(menus, "menu.file", "menu.closeTab").disabled).toBe(true);
  });

  it("follows what the tab says it can do, and runs it", () => {
    const c = commands({ pull: cmd(false) });
    const menus = buildMenus(input({ commands: c }));
    expect(find(menus, "menu.repository", "tb.pull").disabled).toBe(true);
    const fetch = find(menus, "menu.repository", "tb.fetch");
    expect(fetch.disabled).toBe(false);
    fetch.onSelect?.();
    expect(c.fetch.run).toHaveBeenCalledOnce();
  });

  it("marks the view shown and the sidebar state", () => {
    const menus = buildMenus(input({ commands: commands({ view: "history" }), sidebar: { ...DEFAULT_SIDEBAR, open: false } }));
    expect(find(menus, "menu.view", "tab.history").checked).toBe(true);
    expect(find(menus, "menu.view", "tab.changes").checked).toBe(false);
    expect(find(menus, "menu.view", "sidebar.label").checked).toBe(false);
  });

  it("opens and closes the sidebar keeping its width", () => {
    const o = input({ sidebar: { ...DEFAULT_SIDEBAR, width: 333 } });
    find(buildMenus(o), "menu.view", "sidebar.label").onSelect?.();
    expect(o.onSidebar).toHaveBeenCalledWith({ ...DEFAULT_SIDEBAR, open: false, width: 333 });
  });

  it("chooses the theme from a submenu, marking the current one", () => {
    const o = input({ settings: { ...DEFAULT_SETTINGS, theme: "dark" } });
    const sub = find(buildMenus(o), "menu.view", "settings.theme").submenu ?? [];
    expect(sub.map((i) => [i.label, i.checked])).toEqual([["settings.auto", false], ["settings.light", false], ["settings.dark", true]]);
    sub[1].onSelect?.();
    expect(o.onSettings).toHaveBeenCalledWith({ ...DEFAULT_SETTINGS, theme: "light" });
  });

  it("lists the recent repositories by folder name and opens them by path", () => {
    const o = input({ settings: { ...DEFAULT_SETTINGS, recent: ["/home/u/alpha", "/home/u/beta"] } });
    const recent = find(buildMenus(o), "menu.file", "menu.recent");
    expect(recent.disabled).toBe(false);
    expect((recent.submenu ?? []).map((i) => i.label)).toEqual(["alpha", "beta"]);
    recent.submenu?.[1].onSelect?.();
    expect(o.onOpenRecent).toHaveBeenCalledWith("/home/u/beta");
    expect(find(buildMenus(input()), "menu.file", "menu.recent").disabled).toBe(true);
  });

  it("has Quit only where the window can be closed", () => {
    expect(buildMenus(input({ canQuit: false }))[0].items.some((i) => i.label === "menu.quit")).toBe(false);
    expect(buildMenus(input())[0].items.some((i) => i.label === "menu.quit")).toBe(true);
  });
});
