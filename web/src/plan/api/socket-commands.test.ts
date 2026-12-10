import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import background from "@/plan/api/fixtures/background.json";
import snapshot from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import server from "@/plan/api/fixtures/server-info.json";
import commands from "@/plan/api/fixtures/session-commands.json";
import { connectPlanSocket } from "@/plan/api/socket";
import { installChatSubscription } from "@/plan/chat/model";
import { backgroundAtom, planSocketAtom } from "@/plan/state/atoms";
import { commandsAtom } from "@/plan/state/commands-atom";
import { FakeWebSocket } from "@/test/fake-web-socket";

const SESSION = snapshot.session.id;
const OTHER = "00000000-0000-4000-8000-0000000000ff";

let cleanups: Array<() => void> = [];

/** An open plan socket after its hello and the idle chat snapshot of the fixture's session. */
async function connect() {
  const store = createStore();
  const WebSocketImpl = FakeWebSocket as unknown as typeof WebSocket;
  const handle = connectPlanSocket(store, { WebSocketImpl });
  store.set(planSocketAtom, handle);
  cleanups.push(handle.dispose, installChatSubscription(store));
  await vi.advanceTimersByTimeAsync(0);
  const socket = FakeWebSocket.instances[0]!;
  socket.open();
  socket.receiveJson(hello);
  const session = { ...snapshot.session, state: "idle", queued: 0 };
  const idle = { ...snapshot, session, turns: [], queue: [], previous: null };
  socket.receiveJson({
    type: "chat",
    frame: "session_snapshot",
    session_id: session.id,
    snapshot: idle,
  });
  return { store, socket };
}

beforeEach(() => {
  vi.useFakeTimers();
  FakeWebSocket.reset();
  // Every route answers the server's info, so the commands route gives no list of its own.
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation(async () => new Response(JSON.stringify(server))),
  );
});

afterEach(() => {
  cleanups.splice(0).forEach((stop) => stop());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("hands a commands frame to the commands atom and clears it on the next hello", async () => {
  const { store, socket } = await connect();
  expect(store.get(commandsAtom)).toMatchObject({
    session: SESSION,
    state: "loading",
    entries: [],
  });

  socket.receiveJson({ type: "commands", session: SESSION, ...commands });
  expect(store.get(commandsAtom)).toEqual({ session: SESSION, ...commands });

  socket.receiveJson(hello);
  expect(store.get(commandsAtom).entries).toEqual([]);
});

it("drops a commands frame with an unknown entry field", async () => {
  const { store, socket } = await connect();
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const entries = [{ ...commands.entries[0], extra: 1 }];
  socket.receiveJson({ type: "commands", session: SESSION, ...commands, entries });
  expect(store.get(commandsAtom).entries).toEqual([]);
});

it("ignores the frames of a session other than the chat's", async () => {
  const { store, socket } = await connect();
  socket.receiveJson({ type: "commands", session: SESSION, ...commands });
  socket.receiveJson(background);
  expect(background.session).toBe(SESSION);

  socket.receiveJson({
    type: "commands",
    session: OTHER,
    ...commands,
    generation: 7,
    entries: [],
  });
  socket.receiveJson({ ...background, session: OTHER, tasks: [] });
  expect(store.get(commandsAtom)).toEqual({ session: SESSION, ...commands });
  expect(store.get(backgroundAtom)?.session).toBe(SESSION);
  expect(store.get(backgroundAtom)?.tasks).toHaveLength(background.tasks.length);
});
