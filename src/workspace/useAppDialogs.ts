import { useEffect, useState } from "react";
import { type AskpassRequest, askpassAnswer, onAskpassRequest } from "../api";

/** The dialogs of the whole window: clone, settings, About, and the passwords git asks for (in the order they came). */
export function useAppDialogs() {
  const [dialog, setDialog] = useState<"clone" | "settings" | "about" | null>(null);
  // Questions of git wait here, in the order they came; each says which repository it is about.
  const [asks, setAsks] = useState<AskpassRequest[]>([]);

  const answerAsk = (answer: string | null) => {
    const [first] = asks;
    if (!first) return;
    setAsks((q) => q.slice(1));
    void askpassAnswer(first.id, answer).catch(() => {});
  };

  // Git asks for a password while a fetch, pull, push or clone runs: the dialog answers through Rust.
  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | undefined;
    void onAskpassRequest((req) => setAsks((q) => [...q, req])).then((un) => {
      if (stopped) un();
      else unlisten = un;
    });
    return () => {
      stopped = true;
      unlisten?.();
    };
  }, []);

  return { dialog, setDialog, asks, answerAsk };
}

export type AppDialogs = ReturnType<typeof useAppDialogs>;
