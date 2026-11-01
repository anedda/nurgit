import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useState } from "react";
import { cancelNetwork, initRepository, openRepository, type RepoInfo } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { addRecent, recentTimes, type Settings } from "../lib/settingsModel";
import { closeTab as closeNav, moveTab, openTab, type Nav } from "../lib/tabsModel";

/** Which repositories are open (one tab each), which one is in front, and the ways to open and close them.
 * The window always starts on the start page. */
export function useTabs({ settings, onSettings }: { settings: Settings; onSettings: (next: Settings) => void }) {
  const t = useT();
  const [nav, setNav] = useState<Nav<RepoInfo>>({ tabs: [], active: null });
  // What went wrong while opening: shown on the start page.
  const [error, setError] = useState<string | null>(null);
  // Starting a repository waits for the answer here.
  const [confirm, setConfirm] = useState<{ message: string; label: string; run: () => Promise<void> } | null>(null);

  /** A repository is found (opened, cloned, started): bring it to the front, in a new tab unless it is open already. */
  const show = useCallback(
    (info: RepoInfo) => {
      setError(null);
      const recent = addRecent(settings.recent, info.root);
      onSettings({ ...settings, recent, recentAt: recentTimes(settings.recentAt, recent, info.root, Date.now()) });
      setNav((n) => openTab(n, info));
    },
    [onSettings, settings],
  );

  const openPath = useCallback(
    async (path: string) => {
      try {
        show(await openRepository(path));
      } catch (e) {
        setError(describeError(e, t));
      }
    },
    [show, t],
  );

  const openFolder = useCallback(async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") await openPath(picked);
    } catch (e) {
      setError(describeError(e, t));
    }
  }, [openPath, t]);

  /** Starts a repository in a folder chosen by the user, after asking: a wrong folder would be a mess to undo. */
  const initFolder = useCallback(async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked !== "string") return;
      setConfirm({
        message: t("init.confirm", { path: picked }),
        label: t("init.button"),
        run: async () => {
          try {
            show(await initRepository(picked));
          } catch (e) {
            setError(describeError(e, t));
          }
        },
      });
    } catch (e) {
      setError(describeError(e, t));
    }
  }, [show, t]);

  const activate = (index: number) => setNav((n) => ({ ...n, active: index }));
  const goHome = () => setNav((n) => ({ ...n, active: null }));
  /** A tab dragged to a new place: `slot` is its position among the others. */
  const move = (index: number, slot: number) => setNav((n) => moveTab(n, index, slot));

  /** Closes a tab: whatever it was doing on the network is stopped, and the neighbour comes to the front. */
  const closeTab = (index: number) => {
    const closing = nav.tabs[index];
    if (closing) void cancelNetwork(closing.root).catch(() => {});
    setNav((n) => closeNav(n, index));
  };

  return { tabs: nav.tabs, active: nav.active, error, setError, confirm, setConfirm, show, openPath, openFolder, initFolder, activate, goHome, closeTab, move };
}
