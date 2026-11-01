import { createContext, useContext } from "react";
import { DEFAULT_CONTEXT, type DiffView } from "../lib/settingsModel";

export interface DiffViewState {
  view: DiffView;
  setView: (view: DiffView) => void;
  /** Whitespace differences do not count; staging by lines is off meanwhile. */
  ignoreSpace: boolean;
  setIgnoreSpace: (on: boolean) => void;
  /** Long lines wrap. */
  wrap: boolean;
  setWrap: (on: boolean) => void;
  /** Unchanged lines kept around each change. */
  context: number;
  setContext: (lines: number) => void;
}

/** How diffs are drawn, for every diff in the window (they are settings, so they are remembered). */
export const DiffViewContext = createContext<DiffViewState>({
  view: "split",
  setView: () => {},
  ignoreSpace: false,
  setIgnoreSpace: () => {},
  wrap: false,
  setWrap: () => {},
  context: DEFAULT_CONTEXT,
  setContext: () => {},
});

export const useDiffView = (): DiffViewState => useContext(DiffViewContext);
