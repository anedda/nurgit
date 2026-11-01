import type { KeyboardEvent } from "react";
import { describe, expect, it, vi } from "vitest";
import { moveByArrows } from "./fileKeys";

const files = [{ path: "a" }, { path: "b" }, { path: "c" }];
const keyOf = (f: { path: string }) => f.path;

/** A key pressed on a button of the list (`onFile`: it is one) with the buttons the list has. */
function press(key: string, opts: { onFile?: boolean; shift?: boolean } = {}) {
  const buttons = files.map((f) => ({ dataset: { key: f.path }, focus: vi.fn(), scrollIntoView: vi.fn() }));
  const preventDefault = vi.fn();
  const event = {
    key,
    shiftKey: !!opts.shift,
    altKey: false,
    ctrlKey: false,
    metaKey: false,
    preventDefault,
    target: { classList: { contains: (c: string) => (opts.onFile ?? true) && c === "fileitem" } },
    currentTarget: { querySelectorAll: () => buttons },
  } as unknown as KeyboardEvent<HTMLElement>;
  return { event, buttons, preventDefault };
}

describe("moveByArrows", () => {
  it("moves down and up, and the focus goes with the choice", () => {
    const pick = vi.fn();
    const down = press("ArrowDown");
    moveByArrows(down.event, files, keyOf, "a", pick);
    expect(pick).toHaveBeenCalledWith(files[1]);
    expect(down.buttons[1].focus).toHaveBeenCalled();
    expect(down.preventDefault).toHaveBeenCalled();
    moveByArrows(press("ArrowUp").event, files, keyOf, "c", pick);
    expect(pick).toHaveBeenLastCalledWith(files[1]);
  });

  it("goes to the first and to the last with Home and End", () => {
    const pick = vi.fn();
    moveByArrows(press("End").event, files, keyOf, "a", pick);
    expect(pick).toHaveBeenLastCalledWith(files[2]);
    moveByArrows(press("Home").event, files, keyOf, "c", pick);
    expect(pick).toHaveBeenLastCalledWith(files[0]);
  });

  it("stays where it is at the ends, and with no choice yet takes the first", () => {
    const pick = vi.fn();
    moveByArrows(press("ArrowUp").event, files, keyOf, "a", pick);
    moveByArrows(press("ArrowDown").event, files, keyOf, "c", pick);
    expect(pick).not.toHaveBeenCalled();
    moveByArrows(press("ArrowDown").event, files, keyOf, null, pick);
    expect(pick).toHaveBeenCalledWith(files[0]);
  });

  it("does nothing for other keys, with a modifier, or from something that is not a file", () => {
    const pick = vi.fn();
    const letter = press("x");
    moveByArrows(letter.event, files, keyOf, "a", pick);
    expect(letter.preventDefault).not.toHaveBeenCalled();
    moveByArrows(press("ArrowDown", { shift: true }).event, files, keyOf, "a", pick);
    moveByArrows(press("ArrowDown", { onFile: false }).event, files, keyOf, "a", pick);
    expect(pick).not.toHaveBeenCalled();
  });
});
