import { useEffect, useState } from "react";

import { apiGet } from "@/plan/api/client";
import { nicknameCheckSchema } from "@/plan/api/schema";
import { MAX_NAME_CHARS } from "@/plan/header/name-prompt";
import { nameKey } from "@/plan/live/hue";

/** How long typing pauses before the server is asked what a nickname would be saved as. */
export const NICKNAME_CHECK_DELAY_MS = 250;

/**
 * The name `nickname` (trimmed) would be saved as. Nicknames are unique on a planner, so the
 * server numbers a name someone else holds: "Dana" is saved as "Dana 2". Until the server has
 * answered for this exact text, and for your own current name (which a save keeps), it is the
 * text itself.
 */
export function useStoredNickname(nickname: string, ownName: string): string {
  const [answer, setAnswer] = useState<{ asked: string; name: string } | null>(null);
  const ask =
    nickname !== "" &&
    Array.from(nickname).length <= MAX_NAME_CHARS &&
    nameKey(nickname) !== nameKey(ownName);
  useEffect(() => {
    if (!ask) return;
    const abort = new AbortController();
    const timer = setTimeout(() => {
      const path = `/api/nickname?name=${encodeURIComponent(nickname)}`;
      apiGet(path, nicknameCheckSchema, abort.signal)
        .then((result) => {
          if (result.ok && !abort.signal.aborted)
            setAnswer({ asked: nickname, name: result.value.name });
        })
        // A failed check leaves the typed name in the preview; the save answers with the stored one.
        .catch(() => undefined);
    }, NICKNAME_CHECK_DELAY_MS);
    return () => {
      clearTimeout(timer);
      abort.abort();
    };
  }, [ask, nickname]);
  return ask && answer?.asked === nickname ? answer.name : nickname;
}
