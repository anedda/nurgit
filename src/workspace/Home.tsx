import { useEffect, useState } from "react";
import { gitVersion, MIN_GIT, type GitVersion } from "../api";
import BranchIcon from "../components/BranchIcon";
import { TrashIcon } from "../components/Icons";
import Logo from "../components/Logo";
import { useLanguage, useT } from "../i18n/context";
import { describeError } from "../i18n";
import { whenOpened } from "../lib/recentDate";
import { baseName } from "../lib/settingsModel";
import { shortcut } from "../lib/shortcuts";

const formatVersion = (v: GitVersion) => `${v.major}.${v.minor}.${v.patch}`;

type GitState = { kind: "loading" } | { kind: "ok"; version: GitVersion } | { kind: "error"; error: unknown };

interface Props {
  onOpen: () => void;
  onOpenRecent: (root: string) => void;
  onForget: (root: string) => void;
  /** Empties the list of recent repositories (the folders are not touched). */
  onClearRecent: () => void;
  onClone: () => void;
  onInit: () => void;
  onSettings: () => void;
  onAbout: () => void;
  recent: string[];
  /** When each recent repository was opened last (some may have no time: opened before it was kept). */
  recentAt: Record<string, number>;
  /** The repositories that have a tab: the list of recent ones marks them. */
  openRoots: string[];
  error: string | null;
  /** Changes when the git program is changed in the settings: the version is looked up again. */
  gitKey: string | null;
}

const ICON = { fill: "none", stroke: "currentColor", strokeWidth: 1.8, strokeLinecap: "round", strokeLinejoin: "round" } as const;

function CardIcon({ name }: { name: "open" | "clone" | "init" }) {
  const path = {
    open: "M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v1H7.5a2 2 0 00-1.9 1.4L3 18zM5.6 11.4A2 2 0 017.5 10H21l-2.4 7.6a2 2 0 01-1.9 1.4H3",
    clone: "M12 4v11m0 0l-4-4m4 4l4-4M5 20h14",
    init: "M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v9a2 2 0 01-2 2H5a2 2 0 01-2-2zM12 11v6M9 14h6",
  }[name];
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden {...ICON}>
      <path d={path} />
    </svg>
  );
}

/** What the window shows when no repository is open: open, clone or start one, the recent ones, and the git found. */
export default function Home({ onOpen, onOpenRecent, onForget, onClearRecent, onClone, onInit, onSettings, onAbout, recent, recentAt, openRoots, error, gitKey }: Props) {
  const t = useT();
  const lang = useLanguage();
  const now = Date.now();
  const words = { today: t("home.today"), yesterday: t("home.yesterday") };
  const [git, setGit] = useState<GitState>({ kind: "loading" });

  useEffect(() => {
    let gone = false;
    setGit({ kind: "loading" });
    gitVersion().then(
      (version) => !gone && setGit({ kind: "ok", version }),
      (e: unknown) => !gone && setGit({ kind: "error", error: e }),
    );
    return () => {
      gone = true;
    };
  }, [gitKey]);

  const off = git.kind === "error";
  const tooOld = git.kind === "ok" && !git.version.supported;
  const cards = [
    { key: "open", title: t("ws.open"), desc: t("home.openDesc"), keys: shortcut("O"), run: onOpen, primary: true },
    { key: "clone", title: t("home.clone"), desc: t("home.cloneDesc"), keys: shortcut("O", { shift: true }), run: onClone, primary: false },
    { key: "init", title: t("home.init"), desc: t("home.initDesc"), keys: shortcut("N"), run: onInit, primary: false },
  ] as const;
  // Three things the window does that are easy to miss; the key, when there is one, is written for the system in use.
  const tips = [
    { key: "commit", keys: shortcut("Enter") },
    { key: "compare", keys: shortcut("click") },
    { key: "lines", keys: null },
  ] as const;
  return (
    <main className="home">
      <div className="homewrap">
        <header className="homehead">
          <Logo size={72} />
          <div>
            <h1>NurGit</h1>
            <p className="muted">{t("home.tagline")}</p>
          </div>
        </header>
        {/* Without git nothing below works: the reason is up here, where it is seen, not only in the footer. */}
        {git.kind === "error" && <p className="homenote error" role="alert">{describeError(git.error, t)}</p>}
        {tooOld && <p className="homenote warn" role="status">{t("git.tooOld", { version: formatVersion(git.version), min: MIN_GIT })}</p>}
        {error && <p className="homenote error" role="alert">{error}</p>}
        <div className="homebtns">
          {cards.map((c) => (
            <button key={c.key} type="button" className={c.primary ? "homecard primary" : "homecard"} onClick={c.run} disabled={off}>
              <span className="cardicon"><CardIcon name={c.key} /></span>
              <kbd>{c.keys}</kbd>
              <b>{c.title}</b>
              <span className="muted">{c.desc}</span>
            </button>
          ))}
        </div>
        {recent.length > 0 && (
          <section className="recent" aria-label={t("home.recent")}>
            <div className="recenthead">
              <h2>
                {t("home.recent")} <span className="count">{recent.length}</span>
              </h2>
              <button type="button" className="clearlist" title={t("home.clearTitle")} onClick={onClearRecent}>
                <TrashIcon size={14} />
                {t("home.clear")}
              </button>
            </div>
            <ul>
              {recent.map((root) => (
                <li key={root}>
                  <button type="button" className="recentopen" title={root} disabled={off} onClick={() => onOpenRecent(root)}>
                    <span className="recenticon"><BranchIcon /></span>
                    <span className="recenttext">
                      <span className="recentname">
                        <b>{baseName(root)}</b>
                        {openRoots.includes(root) && <span className="openbadge">{t("home.badgeOpen")}</span>}
                      </span>
                      <span className="muted path">{root}</span>
                    </span>
                    {recentAt[root] !== undefined && <span className="recentdate">{whenOpened(recentAt[root], now, words, lang)}</span>}
                    <span className="chev" aria-hidden>›</span>
                  </button>
                  <button type="button" className="recentforget" aria-label={t("home.forget", { name: baseName(root) })} title={t("home.forgetTitle")} onClick={() => onForget(root)}>
                    ×
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
        <section className="tips" aria-label={t("home.tips")}>
          <h2>{t("home.tips")}</h2>
          <div className="tipcards">
            {tips.map((tip) => (
              <div key={tip.key} className="tipcard">
                <div className="tiphead">
                  <b>{t(`home.tip.${tip.key}.title`)}</b>
                  {tip.keys && <kbd>{tip.keys}</kbd>}
                </div>
                <p className="muted">{t(`home.tip.${tip.key}.body`)}</p>
              </div>
            ))}
          </div>
        </section>
        <footer className="homefoot">
          <span className={`gitpill ${git.kind === "ok" ? (tooOld ? "warn" : "ok") : git.kind === "error" ? "error" : ""}`} aria-live="polite">
            <i aria-hidden />
            {git.kind === "loading" && t("git.looking")}
            {git.kind === "ok" && t("git.found", { version: formatVersion(git.version) })}
            {git.kind === "error" && t("git.missing")}
          </span>
          <div className="homelinks">
            <button type="button" className="linkish" onClick={onSettings}>
              {t("home.settings")}
            </button>
            <button type="button" className="linkish" onClick={onAbout}>
              {t("home.about")}
            </button>
          </div>
        </footer>
      </div>
    </main>
  );
}
