import { useStore } from "jotai/react";
import { useRef, useState } from "react";

import { newId } from "@/plan/id";

import { postReviewAction, type ReviewAction, type ReviewAnswer } from "./api";
import { keepReviewPanel, reviewPanelIn } from "./state";

export const REVIEW_NOTE_LIMIT = 1_000;
export const CHANGE_COMMENT_LIMIT = 10_000;
export const QUIET_BUTTON = {
  type: "button",
  className: "plan-button",
  "data-look": "quiet",
} as const;

export type ReviewDocument = {
  feature: string;
  path: string;
  refresh: () => void;
};

type Action = Exclude<ReviewAction, { kind: "answer" }> | ({ kind: "answer" } & ReviewAnswer);

export function useReviewAction({ feature, path, refresh }: ReviewDocument) {
  const store = useStore();
  const sending = useRef(false);
  const previous = useRef<{ payload: string; clientId: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  async function run(action: Action) {
    if (sending.current) return false;
    sending.current = true;
    setBusy(true);
    setError(undefined);
    const before = reviewPanelIn(store, feature, path);
    let request: ReviewAction;
    if (action.kind === "answer") {
      const payload = JSON.stringify(action);
      if (previous.current?.payload !== payload) previous.current = { payload, clientId: newId() };
      request = { ...action, client_id: previous.current.clientId };
    } else request = action;
    const result = await postReviewAction(path, request);
    sending.current = false;
    setBusy(false);
    if (!result.ok) {
      setError(result.message);
      if (result.status === 409 || result.message === "The document changed again.") refresh();
      return false;
    }
    if (action.kind === "answer") previous.current = null;
    if (!keepReviewPanel(store, feature, path, before, result.value)) refresh();
    return true;
  }

  return { busy, error, run };
}
