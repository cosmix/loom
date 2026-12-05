import { atom, useAtom, useStore } from "jotai";
import { useMemo } from "react";

import type { CommandResult } from "@/plan/api/schema-chat";
import { sendChatCommand, type ChatRequest } from "./commands";

export function useRoomAction() {
  const store = useStore();
  const stateAtom = useMemo(() => atom<{ busy: boolean; error?: string }>({ busy: false }), []);
  const [state, setState] = useAtom(stateAtom);
  async function send(command: () => Promise<CommandResult>): Promise<void> {
    if (store.get(stateAtom).busy) return;
    setState({ busy: true });
    try {
      const result = await command();
      setState({ busy: false, error: result.ok ? undefined : (result.error ?? "Command refused") });
    } catch (error) {
      setState({ busy: false, error: error instanceof Error ? error.message : String(error) });
    }
  }
  return {
    ...state,
    send,
    run: (request: ChatRequest) => send(() => sendChatCommand(store, request)),
  };
}
