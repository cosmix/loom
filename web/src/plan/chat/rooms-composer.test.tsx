import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { ChatPanel } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomSnapshotAtom } from "./room-model";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

const at = "2026-12-03T09:00:00Z";
const dana = { id: "dana", display_name: "Dana", email: "dana@example.test" };
const priya = { id: "priya", display_name: "Priya", email: "priya@example.test" };
const room: RoomSnapshot = {
  chat: {
    id: "room",
    feature: "demo",
    name: "Section 5",
    offer: null,
    state: "working",
    people: [dana, priya],
    started_by: dana,
    started_at: at,
    last_message_at: at,
  },
  messages: [],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
  to_claude: false,
};

installPanelLifecycle();

async function mount(snapshot = room) {
  const store = storeFor();
  const server = store.get(serverInfoAtom);
  if (!server) throw new Error("Missing test server info");
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(youAtom, { public_id: dana.id, name: dana.display_name, person: dana });
  store.set(roleFeatureAtom, "demo");
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  store.set(roomSnapshotAtom, snapshot);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const panel = within(screen.getByRole("complementary", { name: "Chat" }));
  // The room's composer is a lazy chunk, so it arrives after the first render.
  const box = await panel.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  return { store, fake, panel, box };
}

it("posts the picked person's id without addressing Claude", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ people: [dana, priya] })),
  );
  const { fake, box } = await mount();
  fireEvent.change(box, { target: { value: "Hello @" } });
  fireEvent.click(await screen.findByRole("option", { name: /Priya.*priya@example.test/ }));
  fireEvent.keyDown(box, { key: "Enter" });

  const post = fake.sent.find((message) => message.type === "chat" && message.command === "post");
  expect(post).toMatchObject({ text: "Hello @Priya ", to_claude: false, mentions: ["priya"] });
  if (!post) throw new Error("Post was not sent");
  fake.receive({
    type: "chat",
    frame: "room",
    room: "accepted",
    chat: "room",
    client_id: post.client_id,
    id: "posted",
  });
});

it("throttles typing and shows up to three names, then Several people, in the polite live region", async () => {
  const { fake, box } = await mount();
  const now = vi.spyOn(Date, "now").mockReturnValue(0);
  fireEvent.change(box, { target: { value: "H" } });
  now.mockReturnValue(1999);
  fireEvent.change(box, { target: { value: "Hi" } });
  now.mockReturnValue(2000);
  fireEvent.change(box, { target: { value: "Hi!" } });
  expect(
    fake.sent.filter((message) => message.type === "chat" && message.command === "typing"),
  ).toHaveLength(2);

  for (const [names, several, label] of [
    [["Dana"], false, "Dana is typing"],
    [["Dana", "Priya"], false, "Dana and Priya are typing"],
    [["Dana", "Priya", "Cass"], false, "Dana, Priya, and Cass are typing"],
    [["Dana", "Priya", "Cass"], true, "Several people are typing"],
    [["Dana", "Priya", "Cass", "Vic"], false, "Several people are typing"],
  ] as const) {
    fake.receive({
      type: "chat",
      frame: "room",
      room: "typing",
      chat: "room",
      names: [...names],
      several,
    });
    expect(screen.getByText(label).closest('[aria-live="polite"]')).toBeTruthy();
  }
});

it("offers Withdraw only on the editor's own queued message", async () => {
  const { fake, panel } = await mount({
    ...room,
    queue: [
      { id: "mine", author: dana, first_line: "My request", waiting_for_claude: true },
      { id: "theirs", author: priya, first_line: "Priya's request", waiting_for_claude: false },
    ],
  });
  const queue = within(panel.getByRole("region", { name: "Queued messages" }));
  const [mine, theirs] = queue.getAllByRole("listitem");
  expect(within(mine).getByText(/waiting for Claude to be free/)).toBeTruthy();
  expect(within(theirs).queryByRole("button", { name: "Withdraw" })).toBeNull();
  fireEvent.click(within(mine).getByRole("button", { name: "Withdraw" }));
  expect(fake.sent).toContainEqual(
    expect.objectContaining({
      command: "withdraw",
      chat: room.chat.id,
      queue_id: "mine",
    }),
  );
});

it("hides Withdraw on a commenter's own queued message after a role change", async () => {
  const { store, panel } = await mount({
    ...room,
    queue: [{ id: "mine", author: dana, first_line: "My request", waiting_for_claude: false }],
  });
  const queue = within(panel.getByRole("region", { name: "Queued messages" }));
  expect(queue.getByRole("button", { name: "Withdraw" })).toBeTruthy();
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  expect(queue.getByText("My request")).toBeTruthy();
  expect(queue.queryByRole("button", { name: "Withdraw" })).toBeNull();
});

it("refills each returned message once and only for its author", async () => {
  const { store, fake, box, panel } = await mount();
  fireEvent.change(box, { target: { value: "draft" } });
  fireEvent.click(panel.getByRole("button", { name: "Stop for everyone" }));
  expect(fake.sent).toContainEqual(expect.objectContaining({ command: "interrupt", chat: "room" }));
  const returned = [
    { person: dana.id, message: "mine", text: "My queued text" },
    { person: priya.id, message: "theirs", text: "Priya's queued text" },
  ];
  fake.receive({ type: "chat", frame: "room", room: "returned", chat: "room", texts: returned });
  act(() => store.set(roomSnapshotAtom, { ...room, returned }));
  expect(box.value).toBe("draft\n\nMy queued text");
  expect(panel.getByRole("log").textContent).not.toContain("My queued text");
});

it("refuses only messages addressed to Claude while the room wraps up", async () => {
  const { fake, box, panel } = await mount({
    ...room,
    chat: { ...room.chat, state: "wrapping_up" },
  });
  const posts = () =>
    fake.sent.filter((message) => message.type === "chat" && message.command === "post");
  fireEvent.change(box, { target: { value: "Keep these @claude words" } });
  fireEvent.keyDown(box, { key: "Enter" });
  expect(panel.getByText("This chat is ending")).toBeTruthy();
  expect(box.value).toBe("Keep these @claude words");
  expect(posts()).toHaveLength(0);
  expect(
    fake.sent.filter((message) => message.type === "chat" && message.command === "typing"),
  ).toHaveLength(1);
  expect(panel.getByRole<HTMLInputElement>("checkbox", { name: "to Claude" }).disabled).toBe(true);

  fireEvent.change(box, { target: { value: "Thanks everyone" } });
  expect(panel.queryByText("This chat is ending")).toBeNull();
  fireEvent.keyDown(box, { key: "Enter" });
  expect(posts()).toEqual([
    expect.objectContaining({ text: "Thanks everyone", to_claude: false, mentions: [] }),
  ]);
});
