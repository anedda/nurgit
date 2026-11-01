import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { historyLoad, historyPosition, historyRows, type CommitRow, type HistoryInfo, type Scope } from "../api";
import { describeError } from "../i18n";
import { useT } from "../i18n/context";
import { ROW, pagesToLoad, visibleRange } from "../lib/graph";

const PAGE = 100;
/** The most commits Shift+click selects together. */
const MAX_RANGE = 200;

/**
 * The list of commits and what is chosen in it. The history is read once into an index (`historyLoad`) and served by
 * windows: only the rows in view are fetched (`rows`), a page at a time. Chosen are one commit (`selected`), a second one
 * to compare it with (`other`, Ctrl+click) or a range (`multi`, Shift+click).
 */
export function useCommitList({ repo, scope, refreshKey, visible }: { repo: string; scope: Scope; refreshKey: string; visible: boolean }) {
  const t = useT();
  const [info, setInfo] = useState<HistoryInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [, bump] = useState(0);
  const rows = useRef(new Map<number, CommitRow>());
  const pages = useRef(new Set<number>());
  /** Who the loaded commits are by: the circles with initials only help when there is more than one. */
  const authors = useRef(new Set<string>());
  const generation = useRef(0);
  const loadedKey = useRef("");
  const listRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(600);

  const [selected, setSelected] = useState<{ index: number; oid: string } | null>(null);
  const selectedOid = useRef<string | null>(null);
  /** A second commit (Ctrl+click) to compare the selected one with. */
  const [other, setOther] = useState<{ index: number; oid: string; subject: string } | null>(null);
  /** Several commits selected with Shift+click: the rows from the one selected to the one clicked (both ends in). */
  const [multi, setMulti] = useState<{ from: number; to: number } | null>(null);

  // Loads the history when the view is shown, the scope changes or the repository did (not on every switch of tab).
  useEffect(() => {
    if (!visible) return;
    const key = `${repo}|${scope}|${refreshKey}`;
    if (loadedKey.current === key) return;
    loadedKey.current = key;
    const mine = ++generation.current;
    void (async () => {
      try {
        const next = await historyLoad(repo, scope);
        if (mine !== generation.current) return;
        rows.current = new Map();
        pages.current = new Set();
        authors.current = new Set();
        setInfo(next);
        setError(null);
        // Stay on the commit the user was looking at, if it is still in the history.
        const oid = selectedOid.current;
        const at = oid ? await historyPosition(oid) : null;
        if (mine !== generation.current) return;
        setOther(null);
        setMulti(null);
        if (oid && at !== null) setSelected({ index: at, oid });
        else {
          selectedOid.current = null;
          setSelected(null);
        }
      } catch (e) {
        if (mine === generation.current) setError(describeError(e, t));
      }
    })();
  }, [visible, repo, scope, refreshKey, t]);

  // The size of the list on screen.
  useLayoutEffect(() => {
    const el = listRef.current;
    if (!el || !visible) return;
    const measure = () => setViewport(el.clientHeight);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [visible, info]);

  const total = info?.total ?? 0;
  const range = useMemo(() => visibleRange(scrollTop, viewport, total), [scrollTop, viewport, total]);

  // Fetches the pages of rows that are in view and not here yet.
  useEffect(() => {
    if (!info || !visible) return;
    const mine = generation.current;
    for (const p of pagesToLoad(range, PAGE, pages.current)) {
      pages.current.add(p);
      historyRows(p * PAGE, PAGE)
        .then((got) => {
          if (mine !== generation.current) return;
          got.forEach((r, i) => {
            rows.current.set(p * PAGE + i, r);
            authors.current.add(r.email);
          });
          bump((n) => n + 1);
        })
        .catch((e) => {
          pages.current.delete(p);
          if (mine === generation.current) setError(describeError(e, t));
        });
    }
  }, [info, range, visible, t]);

  const reveal = useCallback((index: number) => {
    const el = listRef.current;
    if (!el) return;
    const top = index * ROW;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW > el.scrollTop + el.clientHeight) el.scrollTop = top + ROW - el.clientHeight;
  }, []);

  /** The row at `index`; its page is fetched when it is not here yet. */
  const rowAt = useCallback(async (index: number) => {
    let row = rows.current.get(index);
    if (!row) {
      const start = Math.floor(index / PAGE) * PAGE;
      const got = await historyRows(start, PAGE).catch(() => []);
      got.forEach((r, i) => {
        rows.current.set(start + i, r);
        authors.current.add(r.email);
      });
      pages.current.add(start / PAGE);
      bump((n) => n + 1);
      row = rows.current.get(index);
    }
    return row;
  }, []);

  /** Selects the row at `index`; its commit id is known once its page has arrived. */
  const selectIndex = useCallback(
    async (index: number) => {
      reveal(index);
      const row = await rowAt(index);
      if (!row) return;
      selectedOid.current = row.oid;
      setOther(null);
      setMulti(null);
      setSelected({ index, oid: row.oid });
    },
    [reveal, rowAt],
  );

  /** Ctrl+click: the selected commit is compared with this one (again: the comparison is closed). */
  const compareWith = async (index: number) => {
    setMulti(null);
    if (!selected) return void selectIndex(index);
    if (index === selected.index) return;
    if (other?.index === index) return setOther(null);
    const row = await rowAt(index);
    if (row) setOther({ index, oid: row.oid, subject: row.subject });
  };

  /** Shift+click: the commits from the selected one to this one are selected together (the same click again: just one). */
  const selectRange = async (index: number) => {
    if (!selected) return void selectIndex(index);
    const from = Math.min(selected.index, index);
    const to = Math.max(selected.index, index);
    if (from === to || to - from + 1 > MAX_RANGE) return setMulti(null);
    setOther(null);
    // The rows are fetched now, so that the menu has them at once.
    await Promise.all(Array.from({ length: to - from + 1 }, (_, k) => rowAt(from + k)));
    setMulti({ from, to });
  };

  /** The commits of the range, the newest first. */
  const multiRows = (r: { from: number; to: number }) =>
    Array.from({ length: r.to - r.from + 1 }, (_, k) => rows.current.get(r.from + k)).filter((x): x is CommitRow => !!x);

  /** Goes to a commit of the list (the parent named in the panel); false, and nothing happens, if this history does not have it. */
  const jumpTo = async (oid: string): Promise<boolean> => {
    try {
      const at = await historyPosition(oid);
      if (at === null) return false;
      await selectIndex(at);
      return true;
    } catch {
      // The commit is not in this view: stay where we are.
      return false;
    }
  };

  return {
    info,
    error,
    setError,
    rows,
    authors,
    listRef,
    onScroll: (top: number) => setScrollTop(top),
    viewport,
    range,
    total,
    selected,
    other,
    multi,
    selectIndex,
    compareWith,
    selectRange,
    multiRows,
    jumpTo,
    /** Drops the comparison (the panel under the list has its Close button) and the range. */
    closeComparison: () => setOther(null),
    clearMarks: () => {
      setOther(null);
      setMulti(null);
    },
  };
}
