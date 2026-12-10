// The Chat button's decisions and the Chats button's waiting count on a solo planner.
import { cleanup, screen } from "@testing-library/react";
import { beforeAll, expect, it } from "vitest";

import { serverInfoAtom } from "@/plan/state/atoms";
import { waitingDecisionsAtom } from "./decision-counts";
import { installPanelLifecycle } from "./panel-test-kit";
import {
  chatRow,
  FEATURE,
  listOf,
  LOCAL,
  openChat,
  play,
  promptOf,
  seat,
  soloRoom,
  soloStore,
} from "./solo-room-test-kit";
import { screenAtom } from "./screen";

beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const FIRST = chatRow("chat-a", "First chat", "needs_answer");
const SECOND = chatRow("chat-b", "Second chat", "needs_answer");

const chatButton = (decisions: string) =>
  screen.findByRole("button", { name: new RegExp(`^Collapse chat, ${decisions} waiting`) });

it("the solo list counts other chats that need an answer", async () => {
  // With either chat open: one store per order, unmounted before the next.
  await countsWith(FIRST, SECOND);
  cleanup();
  await countsWith(SECOND, FIRST);
});

async function countsWith(open: typeof FIRST, other: typeof FIRST) {
  const store = soloStore();
  seat(store);
  listOf(store, [open, other]);
  await openChat(store, soloRoom(open, { prompts: [promptOf(open.id)] }));
  const two = await chatButton("2 decisions");
  expect(two.textContent).toContain("2");
  expect(
    await screen.findByRole("button", {
      name: "Back to chats, 1 other chat needs an answer",
    }),
  ).toBeTruthy();

  const answered = { ...promptOf(open.id), answer: "allowed", answered_by: LOCAL };
  play(store, { frame: "room", room: "prompt", ...answered });
  listOf(store, [{ ...open, state: "idle" }, other]);
  expect(await chatButton("1 decision")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /2 decisions/ })).toBeNull();
}

it("a hosted Chat button counts no other chat's waiting row", () => {
  const store = soloStore();
  const hosted = { open: false, may_create: false, needs_nickname: false, email_identifies: true };
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted });
  store.set(screenAtom, { feature: FEATURE, plan: null });
  listOf(store, [FIRST, SECOND]);
  expect(store.get(waitingDecisionsAtom)).toBe(0);
});
