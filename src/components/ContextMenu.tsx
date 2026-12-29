import { useEffect, useLayoutEffect, useRef, useState } from "react";

export interface MenuItem {
  label: string;
  /** What the item does (it does not apply to an item with a `submenu`). */
  onClick?: () => void;
  danger?: boolean;
  disabled?: boolean;
  /** Why the item is disabled: shown as a tooltip while it is (it says nothing otherwise). */
  hint?: string;
  /** The whole text, as a tooltip, when the label is only a part of it: the label is cut if it is long. */
  full?: string;
  /** A line above this item. */
  separator?: boolean;
  /** One level of items that opens beside this one, instead of an action. */
  submenu?: MenuItem[];
}

interface Props {
  x: number;
  y: number;
  items: MenuItem[];
  onClose: () => void;
}

/** A menu at the pointer. It closes on Escape, on a click elsewhere, on scroll and when the window loses focus. */
export default function ContextMenu({ x, y, items, onClose }: Props) {
  const ref = useRef<HTMLUListElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });
  // The label of the item whose submenu is open, and whether the submenu goes to the left (no room at the right).
  const [sub, setSub] = useState<string | null>(null);
  const [subLeft, setSubLeft] = useState(false);

  // Kept inside the window.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    setPos({
      left: Math.max(4, Math.min(x, window.innerWidth - r.width - 4)),
      top: Math.max(4, Math.min(y, window.innerHeight - r.height - 4)),
    });
    el.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [x, y]);

  // A submenu is kept inside the window, too: at the left of the menu when there is no room at the right.
  useLayoutEffect(() => {
    if (sub === null) return;
    const el = ref.current?.querySelector<HTMLElement>(".ctxsub");
    if (!el) return;
    const r = el.getBoundingClientRect();
    setSubLeft((left) => (left ? true : r.right > window.innerWidth - 4));
  }, [sub]);

  // Opening a submenu with the keyboard puts the focus on its first item.
  const focusSub = () => window.setTimeout(() => ref.current?.querySelector<HTMLButtonElement>(".ctxsub button:not(:disabled)")?.focus(), 0);
  const parentOf = (label: string | null) => ref.current?.querySelector<HTMLButtonElement>(`button[data-submenu="${CSS.escape(label ?? "")}"]`);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const focused = document.activeElement as HTMLElement | null;
      const inSub = !!focused?.closest(".ctxsub");
      if (e.key === "Escape" || (e.key === "ArrowLeft" && inSub)) {
        e.preventDefault();
        // With a submenu open, only that one closes and the focus goes back to its item.
        if (sub !== null) {
          const parent = parentOf(sub);
          setSub(null);
          parent?.focus();
          return;
        }
        if (e.key === "Escape") onClose();
        return;
      }
      if (e.key === "ArrowRight" && focused?.dataset.submenu !== undefined) {
        e.preventDefault();
        setSub(focused.dataset.submenu);
        focusSub();
        return;
      }
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      e.preventDefault();
      // The arrows move inside the list that has the focus: the menu, or its open submenu.
      const list = focused?.closest("ul") ?? ref.current;
      const buttons = Array.from(list?.querySelectorAll<HTMLButtonElement>(":scope > li > button:not(:disabled)") ?? []);
      if (buttons.length === 0) return;
      const at = buttons.indexOf(focused as HTMLButtonElement);
      const step = e.key === "ArrowDown" ? 1 : -1;
      buttons[(at + step + buttons.length) % buttons.length].focus();
    };
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) onClose();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    window.addEventListener("blur", onClose);
    window.addEventListener("scroll", onClose, true);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("blur", onClose);
      window.removeEventListener("scroll", onClose, true);
    };
  }, [onClose, sub]);

  const leaf = (item: MenuItem, title?: string) => (
    <button
      type="button"
      role="menuitem"
      title={title}
      disabled={item.disabled}
      className={[item.danger ? "danger" : "", item.full !== undefined ? "cut" : ""].filter(Boolean).join(" ") || undefined}
      onClick={() => {
        onClose();
        item.onClick?.();
      }}
    >
      {item.label}
    </button>
  );

  return (
    <ul className="ctxmenu" role="menu" ref={ref} style={pos} onContextMenu={(e) => e.preventDefault()}>
      {items.map((item, i) => (
        // The mouse over an item opens its submenu, if it has one, and closes the one of another item.
        <li key={i} role="none" title={item.disabled ? item.hint : undefined} className={item.separator ? "sep" : undefined} onMouseEnter={() => setSub(item.submenu && !item.disabled ? item.label : null)}>
          {item.submenu ? (
            <>
              <button
                type="button"
                role="menuitem"
                aria-haspopup="menu"
                aria-expanded={sub === item.label}
                data-submenu={item.label}
                disabled={item.disabled}
                className={item.danger ? "hassub danger" : "hassub"}
                onClick={() => setSub(item.label)}
              >
                <span>{item.label}</span>
                <span className="ctxarrow" aria-hidden>›</span>
              </button>
              {sub === item.label && (
                <ul className={subLeft ? "ctxmenu ctxsub left" : "ctxmenu ctxsub"} role="menu">
                  {item.submenu.map((subItem) => (
                    <li key={subItem.label} role="none" title={subItem.disabled ? subItem.hint : undefined} className={subItem.separator ? "sep" : undefined}>
                      {leaf(subItem, subItem.label)}
                    </li>
                  ))}
                </ul>
              )}
            </>
          ) : (
            leaf(item, item.full)
          )}
        </li>
      ))}
    </ul>
  );
}
