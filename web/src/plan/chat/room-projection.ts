import type { ChatSnapshot, SessionState, Turn } from "@/plan/api/schema-chat";
import type { PromptView, RoomSnapshot, RoomState, TurnView } from "@/plan/api/schema-rooms";

export function upsert<T>(items: T[], item: T, matches: (existing: T) => boolean): T[] {
  const index = items.findIndex(matches);
  return index < 0 ? [...items, item] : items.with(index, item);
}

const sessionStates: Record<RoomState, SessionState> = {
  starting: "starting",
  idle: "idle",
  working: "working",
  needs_answer: "permission",
  wrapping_up: "ending",
  ended: "ended",
  stopped: "idle",
};

function projectTurn(view: TurnView, prompts: PromptView[]): Turn {
  const { turn } = view;
  const cards = prompts
    .filter((prompt) => prompt.turn === view.id)
    .map((prompt) => {
      const { answer, card, note } = prompt;
      if (answer == null) return card;
      const status = answer === "allowed" ? "allowed" : "denied";
      return { ...card, status, note: note ?? card.note } as const;
    });
  const items = cards.reduce(
    (items, card) =>
      upsert(
        items,
        card,
        (item) =>
          item.id === card.id ||
          (item.type === "permission" && item.request_id === card.request_id),
      ),
    turn.items,
  );
  return items === turn.items ? turn : { ...turn, items };
}

/**
 * The legacy chat view of a room for `viewer`. A pending prompt waits on its asker alone, so only
 * the asker's projection carries the card and the `permission` state that raise the activity
 * pill, the tab's attention mark and notifications; everyone else sees the room working.
 */
export function projectRoom(
  snapshot: RoomSnapshot | null,
  live: ChatSnapshot,
  viewer: string | undefined,
): ChatSnapshot {
  if (!snapshot) return live;
  const { chat, queue, messages } = snapshot;
  const prompts = snapshot.prompts.filter(
    ({ answer, asker }) => answer != null || asker.id === viewer,
  );
  const waitingOnViewer = prompts.some(({ answer }) => answer == null);
  const state =
    chat.state === "needs_answer" && !waitingOnViewer ? "working" : sessionStates[chat.state];
  const session = live.session;
  const active = state === "working" || state === "permission";
  const known = new Set(snapshot.turns.map((view) => view.turn));
  const turns = [
    ...snapshot.turns.map((view) => projectTurn(view, prompts)),
    ...live.turns.filter((turn) => !known.has(turn)),
  ];
  const runningSince = active
    ? (live.turns.findLast((turn) => turn.open)?.started_at ?? null)
    : null;
  const messagesById = new Map(messages.map((message) => [message.id, message]));
  return {
    session: {
      id: session?.id ?? chat.id,
      kind: session?.kind ?? "authoring",
      model: session?.model ?? "",
      socket: session?.socket ?? "",
      holder: null,
      away_until: null,
      started_at: chat.started_at,
      state_since:
        session?.state === state ? session.state_since : (runningSince ?? chat.started_at),
      working_since: active ? (session?.working_since ?? runningSince) : null,
      last_activity: chat.last_message_at,
      failure: null,
      offer: chat.offer,
      feature: chat.feature,
      plan: session?.plan ?? null,
      fetch_grant: session?.fetch_grant ?? false,
      name: chat.name,
      state,
      queued: queue.length,
    },
    turns,
    queue: queue.map(({ id, first_line }) => ({
      id,
      first_line,
      text: messagesById.get(id)?.text ?? null,
    })),
    previous: null,
  };
}
