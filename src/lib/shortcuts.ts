/** How a shortcut is written for the system in use: `Ctrl+Shift+O`, or `⇧⌘O` on macOS. */
export function shortcut(key: string, opts: { shift?: boolean; mac?: boolean } = {}): string {
  const mac = opts.mac ?? (typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform));
  return mac ? `${opts.shift ? "⇧" : ""}⌘${key}` : `Ctrl+${opts.shift ? "Shift+" : ""}${key}`;
}
