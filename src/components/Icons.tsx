/** Small icons, drawn on a 16-point grid with the stroke of the text: search, cloud (remote), tag, stash, changes, history. */
interface IconProps {
  size?: number;
  strokeWidth?: number;
}

function Glyph({ size = 14, strokeWidth = 1.6, children }: IconProps & { children: React.ReactNode }) {
  return (
    <svg viewBox="0 0 16 16" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={strokeWidth} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      {children}
    </svg>
  );
}

export const SearchIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="M10.5 10.5L14 14" />
  </Glyph>
);

export const CloudIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4.5 12.5a3 3 0 01-.4-6 4 4 0 017.7 1 2.5 2.5 0 01-.3 5z" />
  </Glyph>
);

export const TagIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 2.5h5l6 6-5 5-6-6zM5.5 5.5v.01" />
  </Glyph>
);

/** A box inside a box: a repository inside this one. */
export const SubmoduleIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 2.5h11v11h-11zM8 8h5.5M8 8v5.5" />
  </Glyph>
);

export const StashIcon = (p: IconProps) => (
  <Glyph {...p}>
    <rect x="2.5" y="3" width="11" height="3" rx="0.8" />
    <path d="M3.5 6v6.5a1 1 0 001 1h7a1 1 0 001-1V6M6.5 9h3" />
  </Glyph>
);

export const ChangesIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4 2h5.5L12.5 5v9H4zM9.5 2v3h3M6 8h4M6 10.5h4" />
  </Glyph>
);

export const HistoryIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="8" cy="8" r="6" />
    <path d="M8 4.5V8l2.5 1.5" />
  </Glyph>
);

export const CalendarIcon = (p: IconProps) => (
  <Glyph {...p}>
    <rect x="2.5" y="3.5" width="11" height="10" rx="1.5" />
    <path d="M2.5 6.5h11M5.5 2v3M10.5 2v3" />
  </Glyph>
);

export const TrashIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 4.5h11M6 4.5V3h4v1.5M4 4.5l.6 8.5h6.8l.6-8.5M6.5 7v4M9.5 7v4" />
  </Glyph>
);

export const ChevronUpIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4 10l4-4 4 4" />
  </Glyph>
);

export const ChevronDownIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4 6l4 4 4-4" />
  </Glyph>
);

export const CloseIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4 4l8 8M12 4l-8 8" />
  </Glyph>
);

export const ClearIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="8" cy="8" r="6" />
    <path d="M5.8 5.8l4.4 4.4m0-4.4l-4.4 4.4" />
  </Glyph>
);

export const CopyIcon = (p: IconProps) => (
  <Glyph {...p}>
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
    <path d="M10.5 5.5v-2a1 1 0 00-1-1h-6a1 1 0 00-1 1v6a1 1 0 001 1h2" />
  </Glyph>
);

export const CommitIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="8" cy="8" r="2.6" />
    <path d="M1.5 8h4M10.5 8h4" />
  </Glyph>
);

export const SplitViewIcon = (p: IconProps) => (
  <Glyph {...p}>
    <rect x="2" y="3" width="12" height="10" rx="1.5" />
    <path d="M8 3v10" />
  </Glyph>
);

export const UnifiedViewIcon = (p: IconProps) => (
  <Glyph {...p}>
    <rect x="2" y="3" width="12" height="10" rx="1.5" />
    <path d="M5 6.5h6M5 9.5h6" />
  </Glyph>
);

/** Spaces that do not count: the mark of a space, crossed out. */
export const IgnoreSpaceIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M3 7.5v3h10v-3" />
    <path d="M3 3l10 10" />
  </Glyph>
);

/** Long lines go on the next one: a line, and one that turns back with an arrow. */
export const WrapIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 4h11M2.5 12h3.5" />
    <path d="M2.5 8h8a2 2 0 0 1 0 4H9.5" />
    <path d="M11 10.5L9.5 12 11 13.5" />
  </Glyph>
);

export const BlameIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="3.8" cy="4.6" r="1.3" />
    <path d="M7.5 4.6H14M7.5 8H14M7.5 11.4H12M2.3 8.2h3M2.3 11.6h3" />
  </Glyph>
);

export const ChevronRightIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M6 3.5L10.5 8 6 12.5" />
  </Glyph>
);

export const FolderIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 4.5a1 1 0 0 1 1-1h3l1.2 1.5h4.8a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z" />
  </Glyph>
);

/** Two lines that join into one: a merge. */
export const MergeIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="4" cy="3.5" r="1.5" />
    <circle cx="12" cy="3.5" r="1.5" />
    <circle cx="8" cy="12.5" r="1.5" />
    <path d="M4 5v1.5c0 2.5 4 2.5 4 5M12 5v1.5c0 2.5-4 2.5-4 5" />
  </Glyph>
);

/** A funnel: many changes into one place (squash). */
export const SquashIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 3h11l-4.2 5v4.5l-2.6-1.5V8z" />
  </Glyph>
);

/** Two arrows up: the commits made again on top (rebase). */
export const RebaseIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M5 14V3M2 6l3-3 3 3M11 14V8M9 10l2-2 2 2" />
  </Glyph>
);

/** An asterisk: a pattern that fits many files. */
export const PatternIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M8 2.5v11M3.2 5.2l9.6 5.6M12.8 5.2l-9.6 5.6" />
  </Glyph>
);

export const FileIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M4 2h5.5L12.5 5v9H4zM9.5 2v3h3" />
  </Glyph>
);

export const ExpandIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M5 6.5l3-3 3 3M5 9.5l3 3 3-3" />
  </Glyph>
);

export const PlusIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M8 3.5v9M3.5 8h9" />
  </Glyph>
);

/** Settings: three sliders. A gear is too dense at this size and heavier than the icons around it. */
export const SettingsIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2 4h6M12 4h2M2 8h2M8 8h6M2 12h7M13 12h1" />
    <circle cx="10" cy="4" r="1.6" />
    <circle cx="6" cy="8" r="1.6" />
    <circle cx="11" cy="12" r="1.6" />
  </Glyph>
);

export const MinusIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M3.5 8h9" />
  </Glyph>
);

export const UndoIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M3.5 6.5h6a3 3 0 010 6H6M3.5 6.5l2.5-2.5M3.5 6.5L6 9" />
  </Glyph>
);

export const CheckIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M3.5 8.5l3 3 6-7" />
  </Glyph>
);

/** The analysis of the repository: bars over a baseline. */
export const AnalysisIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M2.5 13.5h11M4.5 13.5V9M8 13.5V4M11.5 13.5V7" />
  </Glyph>
);

/** The size of the repository: a stack of disks. */
export const StorageIcon = (p: IconProps) => (
  <Glyph {...p}>
    <ellipse cx="8" cy="4.5" rx="5" ry="2" />
    <path d="M3 4.5v7c0 1.1 2.2 2 5 2s5-.9 5-2v-7M3 8c0 1.1 2.2 2 5 2s5-.9 5-2" />
  </Glyph>
);

/** The process: steps in a row, one leading to the next. */
export const ProcessIcon = (p: IconProps) => (
  <Glyph {...p}>
    <circle cx="3.5" cy="8" r="1.5" />
    <circle cx="8" cy="8" r="1.5" />
    <circle cx="12.5" cy="8" r="1.5" />
    <path d="M5 8h1.5M9.5 8H11" />
  </Glyph>
);

/** The health of the code: a pulse line. */
export const HealthIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M1.5 8h3l1.5-4 3 8 1.5-4h4" />
  </Glyph>
);

/** Hygiene: a broom. */
export const HygieneIcon = (p: IconProps) => (
  <Glyph {...p}>
    <path d="M9.5 2.5l-3 5M5 7.5l4.5 1.5-1 5H4.5l-1-5z" />
    <path d="M6.5 10.5v2.5M8.5 11v2" />
  </Glyph>
);
