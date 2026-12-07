import type { MessageView, TurnView } from "@/plan/api/schema-rooms";

/**
 * How a room's transcript is ordered. Two rules, kept here so a live frame and a reload from the
 * snapshot, which feed the same data through this one place, draw the same thing:
 *
 * 1. A Claude turn is tied to the one addressed message handed off for it (`TurnView.message`) and
 *    is drawn directly under that message. A message still waiting in the queue has no turn and
 *    is not in the transcript at all, so it has no "Claude, replying to" head until its turn starts.
 * 2. Things stand in the order they were said: messages by sequence number, a turn tied to no
 *    message (one Claude started itself) by its start among them, and a message sent while a turn
 *    runs below that turn's block, which grows in place.
 *
 * Each turn holds its own question's items: the server places a reply Claude Code wrote after its
 * turn's Stop in that turn, so the order of a turn's items is drawn as it arrives.
 */

/** One stop of the transcript: a message with the turn that answers it, or a turn on its own. */
export type Entry =
  | { kind: "message"; message: MessageView; turn: TurnView | undefined }
  | { kind: "turn"; turn: TurnView };

function startedBefore(view: TurnView, message: MessageView): boolean {
  const started = Date.parse(view.turn.started_at);
  const said = Date.parse(message.at);
  // A message this tab has just sent has no recorded time yet and follows what is on screen.
  return !Number.isNaN(started) && !Number.isNaN(said) && started < said;
}

/**
 * The transcript's stops in order (rules 1 and 2). `messages` are the ones to draw, by sequence;
 * a turn tied to none of them is placed before the first message said after it started.
 */
export function arrange(messages: readonly MessageView[], views: readonly TurnView[]): Entry[] {
  const byMessage = new Map(views.map((view) => [view.message, view]));
  const known = new Set(messages.map(({ id }) => id));
  const loose = views.filter((view) => !known.has(view.message));
  const entries: Entry[] = [];
  let next = 0;
  for (const message of messages) {
    for (; next < loose.length && startedBefore(loose[next], message); next++) {
      entries.push({ kind: "turn", turn: loose[next] });
    }
    entries.push({ kind: "message", message, turn: byMessage.get(message.id) });
  }
  for (; next < loose.length; next++) entries.push({ kind: "turn", turn: loose[next] });
  return entries;
}
