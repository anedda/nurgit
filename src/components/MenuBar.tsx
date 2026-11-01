import { useEffect, useRef, useState } from "react";

export interface MenuItem {
  label: string;
  /** Shown at the right; the key itself is handled by whoever builds the menu. */
  shortcut?: string;
  onSelect?: () => void;
  disabled?: boolean;
  /** Shows a mark: a toggle, or the choice that is active in a group. */
  checked?: boolean;
  /** A line before the item. */
  separator?: boolean;
  /** One level of items instead of an action (`onSelect` and `shortcut` do not apply). */
  submenu?: MenuItem[];
}

export interface Menu {
  label: string;
  items: MenuItem[];
}

/**
 * Drop-down menus at the top of the window. `menus` can be a function: it is asked at every redraw, and opening a menu
 * is one, so the items can say what the tab in front can do at that moment.
 */
export default function MenuBar({ menus: source }: { menus: Menu[] | (() => Menu[]) }) {
  const menus = typeof source === "function" ? source() : source;
  const [open, setOpen] = useState<number | null>(null);
  const [sub, setSub] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open === null) return;
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  // Another menu, or none: no submenu stays open.
  useEffect(() => setSub(null), [open]);

  // Opening a menu with the keyboard puts the focus on its first item.
  const focusFirst = (scope: string) => root.current?.querySelector<HTMLButtonElement>(`${scope} button:not(:disabled)`)?.focus();

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (open === null) return;
    const focused = document.activeElement as HTMLElement | null;
    const inSub = !!focused?.closest(".menu-panel.submenu");
    const move = (delta: number) => {
      const panel = focused?.closest(".menu-panel") ?? root.current?.querySelector(".menu-panel");
      const buttons = Array.from(panel?.querySelectorAll<HTMLButtonElement>(":scope > div > button:not(:disabled)") ?? []);
      if (buttons.length === 0) return;
      const i = buttons.indexOf(focused as HTMLButtonElement);
      buttons[(i + delta + buttons.length) % buttons.length].focus();
    };
    const opensSub = focused?.dataset.submenu;
    if (e.key === "ArrowRight" && opensSub !== undefined) {
      setSub(opensSub);
      window.setTimeout(() => focusFirst(".menu-panel.submenu"), 0);
    } else if (e.key === "ArrowRight" && !inSub) setOpen((open + 1) % menus.length);
    else if (e.key === "ArrowLeft" && inSub) {
      const label = sub;
      setSub(null);
      root.current?.querySelector<HTMLButtonElement>(`button[data-submenu="${CSS.escape(label ?? "")}"]`)?.focus();
    } else if (e.key === "ArrowLeft") setOpen((open + menus.length - 1) % menus.length);
    else if (e.key === "ArrowDown") move(1);
    else if (e.key === "ArrowUp") move(-1);
    else return;
    e.preventDefault();
  };

  const leaf = (item: MenuItem) => (
    <button
      type="button"
      role="menuitem"
      disabled={item.disabled}
      onClick={() => {
        setOpen(null);
        item.onSelect?.();
      }}
    >
      <span className="check">{item.checked ? "✓" : ""}</span>
      <span className="menu-label">{item.label}</span>
      {item.shortcut && <span className="menu-shortcut">{item.shortcut}</span>}
    </button>
  );

  const entry = (item: MenuItem) => (
    // The mouse over an item opens its submenu, if it has one, and closes the one of another item.
    <div key={item.label} className="menu-item" onMouseEnter={() => setSub(item.submenu ? item.label : null)}>
      {item.separator && <hr />}
      {item.submenu ? (
        <>
          <button
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={sub === item.label}
            data-submenu={item.label}
            disabled={item.disabled}
            onClick={() => setSub(item.label)}
          >
            <span className="check" />
            <span className="menu-label">{item.label}</span>
            <span className="menu-arrow" aria-hidden>
              ›
            </span>
          </button>
          {sub === item.label && (
            <div className="menu-panel submenu" role="menu">
              {item.submenu.map((subItem) => (
                <div key={subItem.label}>
                  {subItem.separator && <hr />}
                  {leaf(subItem)}
                </div>
              ))}
            </div>
          )}
        </>
      ) : (
        leaf(item)
      )}
    </div>
  );

  return (
    <div className="menubar" role="menubar" ref={root} onKeyDown={onKeyDown}>
      {menus.map((menu, i) => (
        <div className="menu" key={menu.label}>
          <button
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={open === i}
            className={open === i ? "menu-title open" : "menu-title"}
            onClick={() => setOpen(open === i ? null : i)}
            onMouseEnter={() => open !== null && setOpen(i)}
          >
            {menu.label}
          </button>
          {open === i && (
            <div className="menu-panel" role="menu">
              {menu.items.map(entry)}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}
