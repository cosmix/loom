// What plan-chat-screens.mjs plays over the plan socket, from src/plan/api/fixtures: on a route that
// is no feature, one session that is no room; on a feature route (`/f/<slug>`), that feature's chats
// as rooms, with the shots of its list, its new chat and one chat.

import { readFileSync } from "node:fs";

export const fixture = (name) =>
  JSON.parse(
    readFileSync(new URL(`../src/plan/api/fixtures/${name}.json`, import.meta.url), "utf8"),
  );

/**
 * One closed turn: the user's message, two Read rows that fold, the done launch row of the
 * fixture's running agent (its `tool_use_id` is the task's, so the row reads the task's state),
 * and the reply. Each item is a fixture item with its text replaced, so it keeps the wire's keys.
 */
function agentTurn(snapshot, agent) {
  const [base] = snapshot.turns;
  const like = (type, fields) => ({ ...base.items.find((item) => item.type === type), ...fields });
  const tool = (id, fields) => like("tool", { id, status: "done", ...fields });
  const read = (n) =>
    tool(`read-${n}`, { tool_use_id: `toolu_read${n}`, summary: `Read doc/plans/p${n}.md` });
  const launch = tool("agent-1", {
    tool_use_id: agent.tool_use_id,
    name: "Agent",
    summary: agent.label,
    input: JSON.stringify({ description: agent.label, run_in_background: true }),
    result: "Async agent launched",
  });
  const text = "Survey the session bridge in the background while I read the plan.";
  const user = like("user", {
    id: "u1",
    text,
    attachments: [],
    origin: null,
    command: null,
    delivery: "delivered",
  });
  const markdown = "The survey runs in the background. I will report when it ends.";
  const items = [user, read(1), read(2), launch, like("text", { id: "a1", markdown })];
  return { ...base, id: "t1", open: false, changed_files: [], summaries_rebuilding: [], items };
}

/** What the socket plays on a route that is no feature, and the label of the agent row the shots look for. */
export function playedSession() {
  const hello = fixture("hello");
  const snapshot = fixture("chat-snapshot");
  const background = fixture("background");
  const agent = background.tasks.find((task) => task.kind === "agent" && task.state === "running");
  // Held by the viewer, with nothing read-only, so the composer takes the "/".
  const session = { ...snapshot.session, state: "idle", holder: hello.you.name, queued: 0 };
  const turns = [agentTurn(snapshot, agent)];
  const frames = [
    {
      ...hello,
      server: { ...hello.server, read_only: [] },
      presence: { entries: [] },
      authoring: { holder: { ...hello.you, away_since: null, frees_at: null } },
    },
    {
      type: "chat",
      frame: "session_snapshot",
      session_id: session.id,
      snapshot: { session, turns, queue: [], previous: null },
    },
    background,
    { type: "commands", session: session.id, ...fixture("session-commands") },
  ];
  const brief = { ...fixture("session-brief"), session_id: session.id };
  return { frames, brief, agentLabel: agent.label };
}

// The solo rooms ----------------------------------------------------------------------------------

const AT = "2026-10-17T08:00:00Z";
const ASKED = "How does the bridge recover after a restart?";
const REPLY = "It starts a fresh session and replays what the chat holds.";

/** The feature a route is on, or null for a route outside any. */
export function featureOf(url) {
  const found = /^\/f\/([^/]+)/.exec(new URL(url).pathname);
  return found ? decodeURIComponent(found[1]) : null;
}

function chatRow(feature, author, { id, name, state, excerpt }) {
  const ended = state === "ended";
  return {
    id,
    feature,
    name,
    offer: null,
    state,
    people: [author],
    started_by: author,
    started_at: AT,
    last_message_at: AT,
    last_message: { author: null, by_claude: true, excerpt, attachment: null, at: AT },
    ended_by: ended ? author : null,
    ended_at: ended ? AT : null,
  };
}

/** A solo planner's rooms of `feature`: one idle chat with a finished turn, and an ended one. */
function soloRooms(feature) {
  const author = { id: "local", display_name: fixture("hello").you.name };
  const open = chatRow(feature, author, {
    id: "chat-open",
    name: "loom plan: chat",
    state: "idle",
    excerpt: REPLY,
  });
  const ended = chatRow(feature, author, {
    id: "chat-ended",
    name: "loom plan: refine",
    state: "ended",
    excerpt: "The open questions are written into section 2.",
  });
  const [base] = fixture("chat-snapshot").turns;
  const items = [{ ...base.items.find((item) => item.type === "text"), markdown: REPLY }];
  const turn = {
    ...base,
    id: "t1",
    open: false,
    changed_files: [],
    summaries_rebuilding: [],
    items,
  };
  const message = {
    chat: open.id,
    id: "m1",
    seq: 1,
    author,
    text: ASKED,
    attachments: [],
    to_claude: true,
    note: null,
    state: "delivered",
    turn: turn.id,
    at: AT,
  };
  const view = { id: turn.id, asker: author, message: message.id, outcome: "finished" };
  const room = { type: "chat", frame: "room" };
  return {
    list: { ...room, room: "list", feature, chats: [open, ended] },
    snapshot: {
      ...room,
      room: "snapshot",
      chat: open,
      messages: [message],
      turns: [{ ...view, stopped_by: null, turn_key: null, turn }],
      queue: [],
      prompts: [],
      returned: [],
    },
  };
}

/** Plays `feature`'s rooms on a routed socket: the list at once, a chat when it is opened. */
export function playRooms(socket, feature, hello) {
  const rooms = soloRooms(feature);
  const checklists = hello.checklists.map((checklist) => ({ ...checklist, feature }));
  socket.onMessage((payload) => {
    const sent = JSON.parse(payload);
    if (sent.type !== "chat") return;
    if (sent.command === "list") socket.send(JSON.stringify(rooms.list));
    if (sent.command === "open") socket.send(JSON.stringify(rooms.snapshot));
  });
  socket.send(JSON.stringify({ ...hello, checklists }));
  socket.send(JSON.stringify(rooms.list));
}

/**
 * The feature panel's three views: the chat list, a new chat, a chat. `step` records a failure and
 * goes on; `shot(name)` captures the panel.
 */
export async function shootRooms(panel, { step, shot, wait }) {
  const button = (name) => panel.getByRole("button", { name }).first();
  const list = panel.getByRole("list", { name: "Feature chats", exact: true });

  await step("the solo chat list never showed", () => list.waitFor(wait));
  await shot("solo-list");

  await step("the solo new chat never showed", async () => {
    await button("New chat").click(wait);
    await panel.getByRole("textbox", { name: "Message" }).waitFor(wait);
  });
  await shot("solo-new");

  await step("the solo chat never opened", async () => {
    await button(/^(?:Back to chats|Chats)(?:,|$)/).click(wait);
    await list.getByRole("button").first().click(wait);
    await panel.getByText(ASKED, { exact: true }).waitFor(wait);
  });
  await shot("solo-chat");
}
