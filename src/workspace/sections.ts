import type { BranchRef, Remote, RefList, Status } from "../api";
import type { Translate } from "../i18n";
import type { SidebarSection } from "../layout/Sidebar";

/** The sections of the sidebar: branches (with ahead/behind), remotes, tags and stashes. */
export function buildSections(refs: RefList | null, t: Translate, remotes: Remote[] = []): SidebarSection[] {
  return [
    {
      key: "branches",
      title: t("sb.branches"),
      items: [],
      grouped: true,
      groupByPrefix: true,
      currentTag: t("sb.head"),
      entries: (refs?.branches ?? []).map((br) => ({
        id: br.name,
        label: br.name,
        current: br.current,
        badge: br.gone ? "×" : br.ahead || br.behind ? `${br.ahead ? `↑${br.ahead}` : ""}${br.behind ? `↓${br.behind}` : ""}` : undefined,
        // The name of the branch, what it follows, and how far it is from it.
        title: ((follows) => (br.gone ? `${follows} — ${t("sb.gone")}` : br.ahead || br.behind ? `${follows} — ${t("sb.track", { ahead: br.ahead, behind: br.behind })}` : follows))(br.upstream ? `${br.name} → ${br.upstream}` : br.name),
      })),
    },
    {
      key: "remotes",
      title: t("sb.remotes"),
      items: [],
      emptyHint: t("sb.noRemotes"),
      emptyAction: t("sb.addRemoteShort"),
      emptyLabel: t("sb.addRemote"),
      grouped: true,
      foldersOpen: true,
      itemIcon: "cloud",
      folderTitle: (path) => remoteTitle(remotes, path),
      entries: (refs?.remotes ?? []).map((r) => ({ id: r.name, label: r.name, title: remoteTitle(remotes, r.remote, r.name) })),
    },
    {
      key: "tags",
      title: t("sb.tags"),
      items: [],
      grouped: true,
      itemIcon: "tag",
      entries: (refs?.tags ?? []).map((tg) => ({ id: tg.name, label: tg.name })),
    },
    {
      key: "stashes",
      title: t("sb.stashes"),
      items: [],
      itemIcon: "stash",
      entries: (refs?.stashes ?? []).map((st) => ({ id: String(st.index), label: st.message || `stash@{${st.index}}`, title: `stash@{${st.index}}: ${st.message}` })),
    },
  ];
}

/**
 * The history changes when the commit HEAD points to does, or the branch, or what the remote has (see `Status`).
 * New branches, tags and stashes change the labels of the list too. `tick` is an explicit request (F5, the button).
 */
export function historyKey(status: Status | null, refs: RefList | null, tick: number): string {
  const b = status?.branch;
  const refsKey = refs
    ? [...refs.branches.map((x) => x.name + x.oid), ...refs.remotes.map((x) => x.name + x.oid), ...refs.tags.map((x) => x.name + x.oid), ...refs.stashes.map((x) => x.oid)].join(",")
    : "";
  return `${b?.oid ?? ""}|${b?.head ?? ""}|${b?.upstream ?? ""}|${b?.ahead ?? ""}|${b?.behind ?? ""}|${refsKey}|${tick}`;
}

/** What the pointer over a remote (or one of its branches) shows: its name and where it goes; `undefined` for an unknown remote. */
export function remoteTitle(remotes: Remote[], remote: string, label = remote): string | undefined {
  const found = remotes.find((r) => r.name === remote);
  if (!found || !found.url) return undefined;
  return `${label} — ${found.url}${found.pushUrl && found.pushUrl !== found.url ? `\n↑ ${found.pushUrl}` : ""}`;
}

/** The commit a branch, a remote branch, a tag or a stash points to (`null` for anything else). */
export function refOid(refs: RefList | null, section: string, id: string): string | null {
  if (!refs) return null;
  switch (section) {
    case "branches":
      return refs.branches.find((x) => x.name === id)?.oid ?? null;
    case "remotes":
      return refs.remotes.find((x) => x.name === id)?.oid ?? null;
    case "tags":
      return refs.tags.find((x) => x.name === id)?.oid ?? null;
    case "stashes":
      return refs.stashes.find((x) => String(x.index) === id)?.oid ?? null;
    default:
      return null;
  }
}

/**
 * The branches that can be merged into the current one from a commit: the local branches that point to it (not the one
 * that is checked out: it cannot be merged into itself) and the remote ones, by name.
 */
export function mergeableAt(refs: RefList | null, oid: string): string[] {
  return [
    ...branchesAt(refs, oid).filter((b) => b.name !== refs?.head).map((b) => b.name),
    ...(refs?.remotes ?? []).filter((r) => r.oid === oid).map((r) => r.name),
  ];
}

/** The local branches that point to a commit, in the order of the list of references. */
export function branchesAt(refs: RefList | null, oid: string): BranchRef[] {
  return (refs?.branches ?? []).filter((b) => b.oid === oid);
}
