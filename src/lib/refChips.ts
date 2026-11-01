/** The labels of branches and tags on a commit row: which are shown, in what order, and how many are left out. */
export const MAX_CHIPS = 3;

interface Chip {
  kind: string;
  current: boolean;
}

/** The branch that is checked out, or a detached HEAD. */
export const isHeadRef = (r: Chip): boolean => r.kind === "head" || (r.kind === "branch" && r.current);

/** The branch that is checked out goes first; the others keep their order. Past `max` the rest is only counted. */
export function arrangeRefs<T extends Chip>(refs: readonly T[], max = MAX_CHIPS): { shown: T[]; hidden: T[] } {
  const ordered = [...refs.filter(isHeadRef), ...refs.filter((r) => !isHeadRef(r))];
  return { shown: ordered.slice(0, max), hidden: ordered.slice(max) };
}
