import { useEffect, useState } from "react";
import { commitContaining, type Containing } from "../api";

/** The branches and tags that have the commit, while they are being read, read, or could not be. */
export type ContainingState = { kind: "none" } | { kind: "loading" } | { kind: "ready"; found: Containing } | { kind: "error" };

/** Wait a moment before asking: moving through the list with the arrow keys must not start one search for each commit. */
const WAIT_MS = 250;

/**
 * What the Commit tab says of the commit `oid`: where it is contained. It is read only while the tab is in front (`active`),
 * and after a short wait, because on a big repository it takes a moment.
 */
export function useCommitContaining(repo: string, oid: string | null, active: boolean): ContainingState {
  const [state, setState] = useState<ContainingState>({ kind: "none" });
  useEffect(() => {
    if (!active || !oid) {
      setState({ kind: "none" });
      return;
    }
    // What was read for another commit is not shown while this one is read.
    setState({ kind: "loading" });
    let stale = false;
    const timer = window.setTimeout(() => {
      commitContaining(repo, oid)
        .then((found) => !stale && setState({ kind: "ready", found }))
        .catch(() => !stale && setState({ kind: "error" }));
    }, WAIT_MS);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [repo, oid, active]);
  return state;
}
