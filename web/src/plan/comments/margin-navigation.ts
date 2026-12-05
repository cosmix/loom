import { useRef, useState } from "react";

import type { SummaryPassage, ThreadView } from "@/plan/api/schema-comments";

export type Active =
  | { kind: "threads"; ids?: string[]; top?: number }
  | { kind: "new"; passage: SummaryPassage | null };

export function useMarginNavigation(wide: boolean) {
  const [active, setActive] = useState<Active | null>(null);
  const [status, setStatus] = useState("");
  const countButton = useRef<HTMLButtonElement>(null);
  const opener = useRef<HTMLButtonElement | null>(null);
  const restoreFocus = () => {
    const target = opener.current?.isConnected ? opener.current : countButton.current;
    target?.focus({ preventScroll: true });
  };
  const close = () => {
    setActive(null);
    if (wide) restoreFocus();
  };
  const open = (next: Active, button: HTMLButtonElement) => {
    opener.current = button;
    setStatus("");
    setActive(next);
  };
  const posted = (thread: ThreadView) => {
    setActive({ kind: "threads", ids: [thread.id] });
    setStatus("Comment posted");
  };
  return { active, status, countButton, restoreFocus, close, open, posted };
}
