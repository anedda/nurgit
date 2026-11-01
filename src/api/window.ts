// The window itself (title bar commands) and the watcher that tells when a repository changed.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { inTauri } from "./core";

export type ResizeEdge = "North" | "South" | "East" | "West" | "NorthEast" | "NorthWest" | "SouthEast" | "SouthWest";

export type WindowCommand = "minimize" | "toggleMaximize" | "close" | { resize: ResizeEdge };

export async function windowCommand(cmd: WindowCommand): Promise<void> {
  if (!inTauri()) return;
  const w = getCurrentWindow();
  if (cmd === "minimize") await w.minimize();
  else if (cmd === "toggleMaximize") await w.toggleMaximize();
  else if (cmd === "close") await w.close();
  else await w.startResizeDragging(cmd.resize);
}

/** Calls `onChange` with the maximized state now and whenever the window is resized. Returns the way to stop. */
export async function watchMaximized(onChange: (maximized: boolean) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  const w = getCurrentWindow();
  onChange(await w.isMaximized());
  return w.onResized(async () => onChange(await w.isMaximized()));
}

/** Starts watching the working tree of `repo` (each open tab has its own watcher). Changes arrive through `onRepoChanged`. */
export function watchRepository(repo: string): Promise<void> {
  return invoke("watch_repository", { repo });
}

export function unwatchRepository(repo: string): Promise<void> {
  return invoke("unwatch_repository", { repo });
}

/** Calls `onChange` with the root of the repository whenever its files (or its index, HEAD, refs) change. Returns the way to stop. */
export async function onRepoChanged(onChange: (root: string) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  return listen<string>("repo-changed", (e) => onChange(e.payload));
}
