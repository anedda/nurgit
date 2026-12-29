import type { usePaneWidth } from "./usePaneWidth";

/** The divider between the list on the left of a page and what is beside it: drag, arrows, double click for the usual width. */
export default function PaneSplitter({ pane, label, hint }: { pane: ReturnType<typeof usePaneWidth>; label: string; hint: string }) {
  return (
    <div
      className="vsplitter"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      title={hint}
      tabIndex={0}
      onPointerDown={pane.drag}
      onKeyDown={pane.key}
      onDoubleClick={pane.reset}
    >
      <span aria-hidden />
    </div>
  );
}
