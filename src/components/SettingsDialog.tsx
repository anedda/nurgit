import { useEffect, useState } from "react";
import { gitIdentity, programsSet, setGitIdentity, type GitIdentity } from "../api";
import { availableLanguages, describeError } from "../i18n";
import { useLanguage, useT } from "../i18n/context";
import type { Settings, Theme } from "../lib/settingsModel";

interface Props {
  settings: Settings;
  onSave: (next: Settings) => void;
  onCancel: () => void;
  onAbout: () => void;
}

type Check = { kind: "none" } | { kind: "busy" } | { kind: "error"; message: string };

/** The git to use, the theme and the language. Git and the editor are kept by Rust, which asks the system before changing them. */
export default function SettingsDialog({ settings, onSave, onCancel, onAbout }: Props) {
  const t = useT();
  const lang = useLanguage();
  const [gitPath, setGitPath] = useState(settings.gitPath ?? "");
  const [theme, setTheme] = useState<Theme>(settings.theme);
  const [language, setLanguage] = useState(settings.language);
  const [diffTool, setDiffTool] = useState(settings.diffTool ?? "");
  const [editor, setEditor] = useState(settings.editor ?? "");
  const [check, setCheck] = useState<Check>({ kind: "none" });
  // Who the commits are from: git's own configuration, not the settings of the app. `null` while it is being read.
  const [saved, setSaved] = useState<GitIdentity | null>(null);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [idError, setIdError] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    gitIdentity()
      .then((id) => {
        if (stale) return;
        setSaved(id);
        setName(id.name ?? "");
        setEmail(id.email ?? "");
      })
      .catch((e) => !stale && setIdError(describeError(e, t)));
    return () => {
      stale = true;
    };
  }, [settings.gitPath, t]);

  const save = async () => {
    // Git and the editor change only in Rust, after the question of the system; a git that does not answer is not kept.
    const git = gitPath.trim() || null;
    const ed = editor.trim() || null;
    let programs = { git: settings.gitPath, editor: settings.editor };
    if (git !== settings.gitPath || ed !== settings.editor) {
      setCheck({ kind: "busy" });
      try {
        programs = await programsSet(git, ed, lang);
        setCheck({ kind: "none" });
      } catch (e) {
        setCheck({ kind: "error", message: describeError(e, t) });
        return;
      }
    }
    // The identity goes to git only if it was read and then changed; a refusal keeps the dialog open.
    if (saved && (name.trim() !== (saved.name ?? "") || email.trim() !== (saved.email ?? ""))) {
      try {
        await setGitIdentity({ name: name.trim() || null, email: email.trim() || null });
      } catch (e) {
        setIdError(describeError(e, t));
        return;
      }
    }
    onSave({ ...settings, gitPath: programs.git, theme, language, diffTool: diffTool.trim() || null, editor: programs.editor });
  };

  return (
    <div className="modalback" onMouseDown={(e) => e.target === e.currentTarget && onCancel()}>
      <form
        className="modal prompt settings"
        role="dialog"
        aria-modal="true"
        aria-label={t("settings.title")}
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        <h2>{t("settings.title")}</h2>
        <label className="field">
          <span>{t("settings.git")}</span>
          <input type="text" value={gitPath} spellCheck={false} placeholder="git" onChange={(e) => (setGitPath(e.target.value), setCheck({ kind: "none" }))} />
        </label>
        <p className="hint muted">{t("settings.gitHint")}</p>
        <div role="status" aria-live="polite">
          {check.kind === "busy" && <p className="muted">{t("settings.asking")}</p>}
          {check.kind === "error" && <p className="error">{check.message}</p>}
        </div>
        <label className="field">
          <span>{t("settings.diffTool")}</span>
          <input type="text" value={diffTool} spellCheck={false} placeholder="meld" onChange={(e) => setDiffTool(e.target.value)} />
        </label>
        <p className="hint muted">{t("settings.diffToolHint")}</p>
        <label className="field">
          <span>{t("settings.editor")}</span>
          <input type="text" value={editor} spellCheck={false} placeholder="code" onChange={(e) => setEditor(e.target.value)} />
        </label>
        <p className="hint muted">{t("settings.editorHint")}</p>
        <label className="field">
          <span>{t("settings.userName")}</span>
          <input type="text" value={name} disabled={saved === null} autoComplete="name" onChange={(e) => (setName(e.target.value), setIdError(null))} />
        </label>
        <label className="field">
          <span>{t("settings.userEmail")}</span>
          <input type="text" inputMode="email" value={email} disabled={saved === null} autoComplete="email" spellCheck={false} onChange={(e) => (setEmail(e.target.value), setIdError(null))} />
        </label>
        <p className="hint muted">{t("settings.identityHint")}</p>
        {idError && <p className="error" role="alert">{idError}</p>}
        <label className="field">
          <span>{t("settings.theme")}</span>
          <select value={theme} onChange={(e) => setTheme(e.target.value as Theme)}>
            <option value="auto">{t("settings.auto")}</option>
            <option value="light">{t("settings.light")}</option>
            <option value="dark">{t("settings.dark")}</option>
          </select>
        </label>
        <label className="field">
          <span>{t("settings.language")}</span>
          <select value={language} onChange={(e) => setLanguage(e.target.value)}>
            <option value="auto">{t("settings.auto")}</option>
            {availableLanguages().map((l) => (
              <option key={l.code} value={l.code}>
                {l.name}
              </option>
            ))}
          </select>
        </label>
        <div className="modalbtns">
          <button type="button" className="linkish" onClick={onAbout}>
            {t("home.about")}
          </button>
          <span className="grow" />
          <button type="button" onClick={onCancel}>
            {t("confirm.cancel")}
          </button>
          <button type="submit" className="primary">
            {t("settings.save")}
          </button>
        </div>
      </form>
    </div>
  );
}
