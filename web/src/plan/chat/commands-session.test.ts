import { createStore } from "jotai/vanilla";
import { afterEach, describe, expect, it } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import { chatSnapshotSchema, type SessionView } from "@/plan/api/schema-chat";
import { connectionAtom, planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import {
  allowFetchHost,
  allowSessionFetches,
  answerPermission,
  askFetchesAgain,
  endChat,
  interruptChat,
  sendMessage,
  startChat,
  withdrawMessage,
} from "./commands";
import { snapshotAtom } from "./model";

const session: SessionView = {
  ...chatSnapshotSchema.parse(snapshotFixture).session!,
  state: "idle",
  feature: null,
  plan: null,
};

const controls: [string, (store: Store) => Promise<unknown>][] = [
  ["send", (store) => sendMessage(store, "Next")],
  ["withdraw", (store) => withdrawMessage(store, "queue")],
  ["permission", (store) => answerPermission(store, "request", true)],
  ["allow_session_fetches", (store) => allowSessionFetches(store, "request")],
  ["allow_fetch_host", (store) => allowFetchHost(store, "request")],
  ["ask_fetches_again", (store) => askFetchesAgain(store)],
  ["interrupt", (store) => interruptChat(store)],
  ["end", (store) => endChat(store)],
];

let pending: Promise<unknown>[] = [];

function harness(live: SessionView | null) {
  const fake = fakePlanSocket();
  const store = createStore();
  store.set(planSocketAtom, fake.socket);
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: null });
  store.set(snapshotAtom, { session: live, turns: [], queue: [], previous: null });
  const sent = (index = 0) => fake.send.mock.calls[index]![0] as Record<string, unknown>;
  const settle = () => {
    fake.send.mock.calls.forEach(([message]) => {
      const { client_id } = message as { client_id: string };
      fake.receive({ type: "chat", frame: "result", client_id, ok: true, error: null });
    });
  };
  return { store, sent, settle };
}

afterEach(async () => {
  await Promise.all(pending);
  pending = [];
});

describe("a session control names the session the panel shows", () => {
  it.each(controls)("%s sends its session and no chat", (command, run) => {
    const { store, sent, settle } = harness(session);
    pending.push(run(store));

    expect(sent()).toMatchObject({ command, session: session.id });
    expect(sent()).not.toHaveProperty("chat");
    settle();
  });

  it("send with no session to name sends none", async () => {
    const { store } = harness(null);
    const fake = store.get(planSocketAtom)!;

    await expect(sendMessage(store, "Next")).rejects.toThrow("no chat is running");
    expect(fake.send).not.toHaveBeenCalled();
  });

  it.each(controls.filter(([name]) => name !== "send"))(
    "%s with no session to name sends none",
    (command, run) => {
      const { store, sent, settle } = harness(null);
      pending.push(run(store));

      expect(sent().command).toBe(command);
      expect(sent()).not.toHaveProperty("session");
      settle();
    },
  );

  it("a start names no session", () => {
    const { store, sent, settle } = harness(session);
    pending.push(startChat(store, "offer"));

    expect(sent()).not.toHaveProperty("session");
    settle();
  });
});
