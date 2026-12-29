import ChoiceDialog from "../components/ChoiceDialog";
import ConfirmDialog from "../components/ConfirmDialog";
import ContextMenu from "../components/ContextMenu";
import PromptDialog from "../components/PromptDialog";
import PushDialog from "../components/PushDialog";
import RebaseDialog from "../components/RebaseDialog";
import FileHistoryDialog from "../layout/FileHistoryDialog";
import ReflogDialog from "../layout/ReflogDialog";
import RepoIdentityDialog from "../layout/RepoIdentityDialog";
import type { Dialogs } from "./useDialogs";

/** The questions, choices and menus that can be open in one tab. */
export default function TabDialogs({ dialogs, repoName, onCommitMenu }: { dialogs: Dialogs; repoName: string; onCommitMenu: (oid: string, x: number, y: number, done: () => void) => void }) {
  const { pushSpec, setPushSpec, identityOf, setIdentityOf, reflogOf, setReflogOf, fileHistory, setFileHistory, rebasePlan, setRebasePlan, choice, setChoice, menu, setMenu, prompt, setPrompt, confirm, setConfirm } = dialogs;
  return (
    <>
      {choice && <ChoiceDialog message={choice.message} choices={choice.choices} onCancel={() => setChoice(null)} />}
      {identityOf && <RepoIdentityDialog repo={identityOf} name={repoName} onClose={() => setIdentityOf(null)} onSaved={() => undefined} />}
      {reflogOf && <ReflogDialog repo={reflogOf} onClose={() => setReflogOf(null)} onMenu={onCommitMenu} />}
      {fileHistory && (
        <FileHistoryDialog
          repo={fileHistory.repo}
          path={fileHistory.path}
          onClose={() => setFileHistory(null)}
          onRestore={(commit) => {
            const { onRestore } = fileHistory;
            setFileHistory(null);
            onRestore(commit);
          }}
        />
      )}
      {rebasePlan && (
        <RebaseDialog
          onto={rebasePlan.label ?? rebasePlan.onto}
          preset={rebasePlan.preset}
          commits={rebasePlan.commits}
          onCancel={() => setRebasePlan(null)}
          onStart={(steps) => {
            const { start } = rebasePlan;
            setRebasePlan(null);
            start(steps);
          }}
        />
      )}
      {menu && <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />}
      {prompt && (
        <PromptDialog
          spec={prompt}
          onCancel={() => setPrompt(null)}
          onSubmit={(value, extra, checked) => {
            const job = prompt.run;
            setPrompt(null);
            void job(value, extra, checked);
          }}
        />
      )}
      {pushSpec && <PushDialog spec={pushSpec} onClose={() => setPushSpec(null)} />}
      {confirm && (
        <ConfirmDialog
          message={confirm.message}
          confirmLabel={confirm.label}
          onCancel={() => setConfirm(null)}
          onConfirm={() => {
            const job = confirm.run;
            setConfirm(null);
            void job();
          }}
        />
      )}
    </>
  );
}
