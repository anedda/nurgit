import type { SubmoduleDiff } from "../api";
import { useT } from "../i18n/context";

const short = (oid: string | null) => oid?.slice(0, 7) ?? "—";

/** The change of a submodule: from which commit to which, and the commits that come with it or go away. */
export default function SubmoduleChange({ diff }: { diff: SubmoduleDiff }) {
  const t = useT();
  const { from, to, commits } = diff;
  return (
    <div className="submodulediff">
      <p className="muted">{t("diff.submodule")}</p>
      {from !== to && (
        <p className="smrange">
          <code className="hashchip">{short(from)}</code>
          <span aria-hidden>→</span>
          <code className="hashchip">{short(to)}</code>
          <span className="muted">{from === null ? t("sm.added") : to === null ? t("sm.removed") : t("sm.commits", { count: commits.length })}{diff.more ? "+" : ""}</span>
        </p>
      )}
      {diff.dirty && <p>{t("sm.dirty")}</p>}
      {from !== null && to !== null && from !== to && !diff.listed && <p className="muted">{t("sm.notListed")}</p>}
      {commits.length > 0 && (
        <ul>
          {commits.map((c) => (
            <li key={c.oid} className={c.added ? "add" : "del"}>
              <span className="sign">{c.added ? "+" : "−"}</span>
              <code>{short(c.oid)}</code>
              <span>{c.subject}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
