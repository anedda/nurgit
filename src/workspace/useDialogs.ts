import { useState } from "react";
import { type FileCommit, type PlanCommit, type RebaseStep, type StepAction } from "../api";
import { type Choice } from "../components/ChoiceDialog";
import { type MenuItem } from "../components/ContextMenu";
import { type PromptSpec } from "../components/PromptDialog";
import { type PushSpec } from "../components/PushDialog";

/** The questions of one tab that wait for the user: a confirmation before something destructive, a name to type,
 * a choice, a context menu. (The ones of the whole window are in `useTabs` and `useAppDialogs`.) */
export function useDialogs() {
  const [choice, setChoice] = useState<{ message: string; choices: Choice[] } | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null);
  const [prompt, setPrompt] = useState<PromptSpec | null>(null);
  // Where to push a branch.
  const [pushSpec, setPushSpec] = useState<PushSpec | null>(null);
  // A destructive action waits here for the answer of the dialog.
  const [confirm, setConfirm] = useState<{ message: string; label: string; run: () => Promise<void> } | null>(null);
  // The plan of an interactive rebase being arranged.
  const [rebasePlan, setRebasePlan] = useState<{ onto: string; label?: string; commits: PlanCommit[]; preset?: Record<string, StepAction>; start: (steps: RebaseStep[]) => void } | null>(null);
  // The history of one file.
  const [fileHistory, setFileHistory] = useState<{ repo: string; path: string; onRestore: (commit: FileCommit) => void } | null>(null);
  // The reflog of HEAD (the repository it is about).
  const [reflogOf, setReflogOf] = useState<string | null>(null);
  // The name and email of the commits of the repository (the repository it is about).
  const [identityOf, setIdentityOf] = useState<string | null>(null);
  return { pushSpec, setPushSpec, identityOf, setIdentityOf, reflogOf, setReflogOf, fileHistory, setFileHistory, rebasePlan, setRebasePlan, choice, setChoice, menu, setMenu, prompt, setPrompt, confirm, setConfirm };
}

export type Dialogs = ReturnType<typeof useDialogs>;
