import type { RepoInfo } from "../api";
import AboutDialog from "../components/AboutDialog";
import AskpassDialog from "../components/AskpassDialog";
import CloneDialog from "../components/CloneDialog";
import ConfirmDialog from "../components/ConfirmDialog";
import SettingsDialog from "../components/SettingsDialog";
import type { Settings } from "../lib/settingsModel";
import type { AppDialogs as AppDialogsState } from "./useAppDialogs";

interface Props {
  app: AppDialogsState;
  settings: Settings;
  onSaveSettings: (next: Settings) => void;
  /** A repository was cloned: show it. */
  onCloned: (info: RepoInfo) => void;
  /** Starting a repository waits for the answer here. */
  confirm: { message: string; label: string; run: () => Promise<void> } | null;
  onConfirmDone: () => void;
}

/** The dialogs of the whole window: passwords, clone, settings, About, and the question before a new repository. */
export default function AppDialogs({ app, settings, onSaveSettings, onCloned, confirm, onConfirmDone }: Props) {
  const { dialog, setDialog, asks, answerAsk } = app;
  return (
    <>
      {dialog === "clone" && (
        <CloneDialog
          onCancel={() => setDialog(null)}
          onDone={(info) => {
            setDialog(null);
            onCloned(info);
          }}
        />
      )}
      {dialog === "settings" && (
        <SettingsDialog
          settings={settings}
          onCancel={() => setDialog(null)}
          onAbout={() => setDialog("about")}
          onSave={(next) => {
            setDialog(null);
            onSaveSettings(next);
          }}
        />
      )}
      {dialog === "about" && <AboutDialog onClose={() => setDialog(null)} />}
      {confirm && (
        <ConfirmDialog
          message={confirm.message}
          confirmLabel={confirm.label}
          onCancel={onConfirmDone}
          onConfirm={() => {
            const job = confirm.run;
            onConfirmDone();
            void job();
          }}
        />
      )}
      {/* Git waits for the answer while another dialog (the clone) is open: the question is above all of them. */}
      {asks.length > 0 && <AskpassDialog key={asks[0].id} request={asks[0]} onAnswer={answerAsk} />}
    </>
  );
}
