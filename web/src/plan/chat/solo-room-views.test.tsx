// A solo planner's room views: the people surfaces are absent, the words fit one author, and
// write controls follow authoring.
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { beforeAll, expect, it, vi } from "vitest";

import { featureRolesAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { chatMentionsAtom } from "./chat-mentions";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import {
  chatRow,
  commandsOf,
  DANA,
  FEATURE,
  listOf,
  message,
  openChat,
  play,
  promptOf,
  seat,
  soloRoom,
  soloStore,
} from "./solo-room-test-kit";
import { RoomGuide } from "./room-guide";
import { socketFor, suggestion } from "./suggestion-cards-test-kit";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const WORKING = chatRow("chat-working", "Tidy section 2", "working");
const ENDED = chatRow("chat-ended", "Plan kickoff", "ended");
const MENTION = {
  feature: FEATURE,
  chat: ENDED.id,
  title: ENDED.name,
  count: 2,
  by: ["Dana"],
  at: "2026-12-03T09:00:00Z",
};

const panel = () => screen.findByRole("complementary", { name: "Chat" });

it("a solo list draws no starter, no people and no mention count", async () => {
  const store = soloStore();
  seat(store);
  store.set(chatMentionsAtom, [MENTION]);
  listOf(store, [WORKING, ENDED]);
  const row = await screen.findByRole("button", { name: new RegExp(`^${WORKING.name}`) });
  expect(row.getAttribute("title")).toBeNull();
  const text = (await panel()).textContent ?? "";
  expect(text).not.toMatch(/Started by|Ended by|Here now|mention|everyone|Ada/i);
  expect(screen.queryByText("@2")).toBeNull();
});

it("a solo list with no chat says No chats yet and names nobody", async () => {
  const store = soloStore();
  seat(store);
  listOf(store, [ENDED]);
  fireEvent.click(await screen.findByRole("button", { name: "Back to chats" }));
  listOf(store, []);
  expect(await screen.findByText("No chats yet")).toBeTruthy();
  expect((await panel()).textContent ?? "").not.toMatch(/everyone|@name|person/i);
});

it("a solo chat draws no author, asker, typing line or mention", async () => {
  const store = soloStore();
  seat(store);
  store.set(chatMentionsAtom, [MENTION]);
  const room = soloRoom(WORKING, { messages: [message("m-first", 1, "first", WORKING.id)] });
  listOf(store, [WORKING, ENDED]);
  await openChat(store, room);
  play(store, { frame: "room", room: "typing", chat: WORKING.id, names: ["Dana"], several: false });
  expect(await screen.findByText("first")).toBeTruthy();
  const text = (await panel()).textContent ?? "";
  expect(text).not.toMatch(/Ada|Dana|typing|replying to|mention|everyone/i);
  expect(text).not.toMatch(/to Claude/);
});

it("a solo new chat shows the three guide points", async () => {
  const store = soloStore();
  seat(store);
  listOf(store, [ENDED]);
  const points = await screen.findAllByRole("listitem");
  expect(points.map((point) => point.textContent)).toEqual([
    "Your first message starts the chat.",
    "Every message goes to Claude.",
    "Your other chats on this feature keep running.",
  ]);
});

it("a hosted new chat keeps its one line", () => {
  const store = storeFor();
  const hosted = { open: false, may_create: false, needs_nickname: false, email_identifies: true };
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted });
  render(
    <Provider store={store}>
      <RoomGuide />
    </Provider>,
  );
  expect(
    screen.getByText("Your first message starts the chat. Everyone on this feature can read it."),
  ).toBeTruthy();
  expect(screen.queryByRole("listitem")).toBeNull();
});

it("a solo holder stops a turn and ends a chat", async () => {
  const store = soloStore();
  const fake = seat(store);
  vi.stubGlobal("confirm", () => true);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING));
  fireEvent.click(await screen.findByRole("button", { name: "Stop" }));
  expect(commandsOf(fake, "interrupt")[0]).toMatchObject({ chat: WORKING.id });
  fireEvent.click(await screen.findByRole("button", { name: "End chat" }));
  expect(commandsOf(fake, "end")[0]).toMatchObject({ chat: WORKING.id });
});

it("a read-only solo browser has no Stop and no End chat", async () => {
  const store = soloStore(DANA);
  seat(store);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING));
  expect(await screen.findByRole("log")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Stop/ })).toBeNull();
  expect(screen.queryByRole("button", { name: "End chat" })).toBeNull();
});

it("a read-only solo browser sees a pending prompt and no answer buttons", async () => {
  const room = soloRoom(WORKING, { prompts: [promptOf(WORKING.id)] });
  const store = soloStore(DANA);
  seat(store);
  listOf(store, [WORKING]);
  await openChat(store, room);
  const cards = await screen.findAllByLabelText(/^Permission:/);
  expect(cards.length).toBeGreaterThan(0);
  expect(screen.queryAllByRole("button", { name: /allow|deny/i })).toEqual([]);
  expect((await panel()).textContent ?? "").not.toMatch(/Waiting for|asked/);
});

it("a solo holder answers a prompt, and the outcome names nobody", async () => {
  const store = soloStore();
  const fake = seat(store);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING, { prompts: [promptOf(WORKING.id)] }));
  fireEvent.click(await screen.findByRole("button", { name: /allow/i }));
  expect(commandsOf(fake, "permission")[0]).toMatchObject({ chat: WORKING.id });
  const answered = {
    ...promptOf(WORKING.id),
    answer: "allowed",
    answered_by: { ...DANA, id: "d" },
  };
  play(store, { frame: "room", room: "prompt", ...answered });
  const outcome = await screen.findByRole("group", { name: /^Permission:/ });
  expect(within(outcome).getByText(/^Allowed: /)).toBeTruthy();
});

it("a suggestion card shows in a solo room view", async () => {
  const store = soloStore();
  seat(store);
  const feed = socketFor(store);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING));
  act(() => feed.receive(suggestion));
  expect(await screen.findByText("Suggestions (1)")).toBeTruthy();
});

it("a hosted room view draws no suggestion cards", async () => {
  const store = storeFor();
  const hosted = { open: false, may_create: false, needs_nickname: false, email_identifies: true };
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted });
  store.set(featureRolesAtom, new Map([[FEATURE, "editor"]]));
  seat(store);
  const feed = socketFor(store);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING));
  act(() => feed.receive(suggestion));
  expect(await screen.findByRole("log")).toBeTruthy();
  expect(screen.queryByText("Suggestions (1)")).toBeNull();
});
