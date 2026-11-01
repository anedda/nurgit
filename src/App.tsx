import { useEffect, useMemo, useState } from "react";
import { inTauri, programsGet, programsSet } from "./api";
import TitleBar from "./components/TitleBar";
import { I18nProvider } from "./i18n/context";
import { resolveLanguage, systemLanguages } from "./i18n";
import type { Settings } from "./lib/settingsModel";
import { loadSettings, saveSettings } from "./settings";
import LayoutPreview from "./layout/LayoutPreview";
import Workspace from "./workspace/Workspace";

export default function App() {
  const [settings, setSettings] = useState<Settings>(loadSettings);
  const lang = useMemo(() => resolveLanguage(settings.language, systemLanguages()), [settings.language]);
  const change = (next: Settings) => {
    saveSettings(next);
    setSettings(next);
  };
  // Git and the editor are the ones Rust keeps. The first time, a choice the window kept before goes to Rust, with the
  // question of the system; whatever the answer, the window then shows what Rust has.
  useEffect(() => {
    let gone = false;
    const local = loadSettings();
    programsGet()
      .then(async (p) => {
        if (!p.git && !p.editor && (local.gitPath || local.editor)) {
          p = await programsSet(local.gitPath, local.editor, lang).catch(() => p);
        }
        if (gone) return;
        setSettings((s) => {
          const next = { ...s, gitPath: p.git, editor: p.editor };
          saveSettings(next);
          return next;
        });
      })
      .catch(() => {
        // Outside the app (a plain browser) there is no Rust: the settings stay as they are.
      });
    return () => {
      gone = true;
    };
    // Once, at the start.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // The theme chosen by hand goes on the root element (see styles/00-tokens.css); "auto" follows the system.
  useEffect(() => {
    const root = document.documentElement;
    if (settings.theme === "auto") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", settings.theme);
  }, [settings.theme]);
  // `?layout` shows the changes view with sample data instead of the real window.
  const preview = useMemo(() => new URLSearchParams(window.location.search).has("layout"), []);
  return (
    <I18nProvider lang={lang}>
      {preview ? (
        <>
          <TitleBar title="NurGit" custom={inTauri()} />
          <LayoutPreview />
        </>
      ) : (
        <Workspace settings={settings} onSettings={change} customTitleBar={inTauri()} />
      )}
    </I18nProvider>
  );
}
