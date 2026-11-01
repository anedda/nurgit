import { useCallback, useEffect, useRef, useState } from "react";
import type { SidebarState } from "../lib/sidebarModel";
import { loadSidebar, saveSidebar } from "../settings";

/**
 * The state of the sidebar, shared by every tab. `persist` is false while the edge is being dragged and true at the end,
 * so the storage is written once. `Ctrl+B` (⌘B on macOS) opens and closes it while a repository is in front.
 */
export function useSidebar(enabled: boolean) {
  const [sidebar, setSidebar] = useState<SidebarState>(loadSidebar);
  const latest = useRef(sidebar);
  latest.current = sidebar;

  const change = useCallback((next: SidebarState, persist: boolean) => {
    latest.current = next;
    setSidebar(next);
    if (persist) saveSidebar(next);
  }, []);

  const toggle = useCallback(() => change({ ...latest.current, open: !latest.current.open }, true), [change]);

  useEffect(() => {
    if (!enabled) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "b") {
        e.preventDefault();
        toggle();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [enabled, toggle]);

  return { sidebar, change, toggle };
}
