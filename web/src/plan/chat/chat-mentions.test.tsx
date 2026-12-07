import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, describe, expect, it } from "vitest";

import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import {
  chatMentionsAtom,
  mentionCountForFeatureAtom,
  mentionedBy,
  mentionNoticeAtom,
  raiseMentionNotice,
  unseenMentions,
  type ChatMention,
} from "./chat-mentions";
import { ChatPanel, ChatRegistrations } from "./panel";
import { ChatSheetButton } from "./panel-collapse";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { screenAtom } from "./screen";

beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const dana = { id: "dana", display_name: "Dana" };
const at = "2026-12-03T09:00:00Z";
const chat = (id: string, name: string): ChatRow => ({
  id,
  feature: "demo",
  name,
  offer: null,
  state: "idle",
  people: [dana],
  started_by: dana,
  started_at: at,
  last_message_at: at,
  last_message: null,
  ended_by: null,
  ended_at: null,
});
const wording = chat("wording", "Viewer role wording");
const review = chat("review", "Section 05 review");
const glossary = chat("glossary", "Glossary pass");
const room = (row: ChatRow): RoomSnapshot => ({
  chat: row,
  messages: [],
  turns: [],
  queue: [],
  prompts: [],
  returned: [],
});
const mention = (row: ChatRow, count: number, by: string[], when = at): ChatMention => ({
  feature: row.feature,
  chat: row.id,
  title: row.name,
  count,
  by,
  at: when,
});
const MENTIONS = [
  mention(review, 2, ["Salata"], "2026-12-03T10:00:00Z"),
  mention(glossary, 1, ["Ada", "Bo"]),
  { ...mention(wording, 4, ["Cass"]), feature: "other", chat: "elsewhere" },
];

function seat(mentions: ChatMention[] = MENTIONS, open: RoomSnapshot | null = null) {
  const store = storeFor();
  store.set(serverInfoAtom, {
    ...store.get(serverInfoAtom)!,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  store.set(roomListsAtom, new Map([["demo", [wording, review, glossary]]]));
  store.set(roomSnapshotAtom, open);
  store.set(chatMentionsAtom, mentions);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatRegistrations />
        <ChatSheetButton />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  return { store, fake };
}

describe("mention words", () => {
  it.each([
    [["Salata"], "Salata mentioned you"],
    [["Salata", "Ada"], "Salata and Ada mentioned you"],
    [["Salata", "Ada", "Bo"], "Salata and 2 others mentioned you"],
    [["Salata", "Salata"], "Salata mentioned you"],
    [[], "Someone mentioned you"],
  ])("says who mentioned the reader for %j", (by, words) => {
    expect(mentionedBy(by)).toBe(words);
  });

  it("counts a feature's mentions across its chats and no other feature's", () => {
    const store = createStore();
    store.set(chatMentionsAtom, MENTIONS);
    const count = store.get(mentionCountForFeatureAtom);
    expect(count("demo")).toBe(3);
    expect(count("other")).toBe(4);
    expect(count("none")).toBe(0);
    expect(count(null)).toBe(0);
  });

  it("lists a feature's unseen mentions newest first, without the open chat's", () => {
    expect(unseenMentions(MENTIONS, "demo", null).map((item) => item.chat)).toEqual([
      "review",
      "glossary",
    ]);
    expect(unseenMentions(MENTIONS, "demo", "review").map((item) => item.chat)).toEqual([
      "glossary",
    ]);
  });
});

describe("the Chat button", () => {
  const trigger = () => document.querySelector<HTMLElement>("[data-chat-sheet-trigger]")!;

  it("wears the feature's mention count and says it in its name", () => {
    seat();
    expect(trigger().getAttribute("aria-label")).toBe("Collapse chat, 3 mentions");
    const counts = trigger().querySelectorAll(".plan-count");
    expect([...counts].map((count) => count.textContent)).toEqual(["@3"]);
  });

  it("says one mention in the singular and nothing with none", () => {
    const { store } = seat([mention(review, 1, ["Salata"])]);
    expect(trigger().getAttribute("aria-label")).toBe("Collapse chat, 1 mention");
    act(() => store.set(chatMentionsAtom, []));
    expect(trigger().getAttribute("aria-label")).toBe("Collapse chat");
    expect(trigger().querySelector(".plan-count")).toBeNull();
  });
});

describe("the Chats list", () => {
  it("marks a chat that mentions the reader with who did and how often, and no other row", async () => {
    seat();
    const rows = within(await screen.findByRole("list", { name: "Feature chats" })).getAllByRole(
      "listitem",
    );
    const byTitle = (title: string) => rows.find((row) => row.textContent?.includes(title))!;
    const marked = byTitle("Section 05 review");
    expect(marked.hasAttribute("data-mentioned")).toBe(true);
    expect(within(marked).getByText("Salata mentioned you")).toBeTruthy();
    expect(within(marked).getByText("2 mentions")).toBeTruthy();
    // The mention is a line of its own under what every row says.
    expect(within(marked).getByText("Started by Dana")).toBeTruthy();
    expect(within(byTitle("Glossary pass")).getByText("Ada and Bo mentioned you")).toBeTruthy();
    const plain = byTitle("Viewer role wording");
    expect(plain.hasAttribute("data-mentioned")).toBe(false);
    expect(within(plain).getByText("Started by Dana")).toBeTruthy();
    expect(within(plain).queryByText(/mentioned you/)).toBeNull();
    // The chats that mention the reader lead the list, the newest mention first.
    expect(rows.map((row) => row.querySelector("strong")!.textContent)).toEqual([
      "Section 05 review",
      "Glossary pass",
      "Viewer role wording",
    ]);
  });

  it("keeps a line for each unseen mention under an open chat's head, and opens that chat", async () => {
    const { store, fake } = seat(MENTIONS, room(wording));
    await screen.findByRole("log");
    const lines = within(screen.getByRole("list", { name: "Chats that mention you" }));
    const line = lines.getByRole("button", { name: /Salata mentioned you in Section 05 review/ });
    expect(within(line).getByText("2 mentions")).toBeTruthy();
    expect(lines.getAllByRole("button")).toHaveLength(2);
    fireEvent.click(line);
    expect(store.get(selectRoomAtom)).toBe("review");
    expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: "review" });
  });

  it("draws no line for the chat that is open: its mentions are on screen", async () => {
    seat(MENTIONS, room(review));
    await screen.findByRole("log");
    const lines = within(screen.getByRole("list", { name: "Chats that mention you" }));
    expect(lines.getAllByRole("button")).toHaveLength(1);
    expect(lines.getByRole("button", { name: /Ada and Bo mentioned you in Glossary pass/ }));
  });

  it("has no mention list when nothing mentions the reader", () => {
    seat([]);
    expect(screen.queryByRole("list", { name: "Chats that mention you" })).toBeNull();
  });
});

describe("the mention notice", () => {
  const notice = { feature: "demo", chat: "review", title: "Section 05 review", by: "Salata" };

  it("is a live region that is on the page before a notice is raised", () => {
    const { store } = seat();
    const region = document.querySelector(".chat-mention-notice-host")!;
    expect(region.getAttribute("role")).toBe("status");
    expect(region.textContent).toBe("");
    act(() => raiseMentionNotice(store, notice));
    expect(region.textContent).toContain("Salata mentioned you in Section 05 review");
  });

  it("opens the chat it names and goes away", () => {
    const { store, fake } = seat();
    act(() => raiseMentionNotice(store, notice));
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(store.get(selectRoomAtom)).toBe("review");
    expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: "review" });
    expect(store.get(mentionNoticeAtom)).toBeNull();
    expect(screen.queryByText(/mentioned you in/)).toBeNull();
  });

  it("opens its chat from another feature's page, by way of that feature", async () => {
    const { store, fake } = seat();
    expect(store.get(screenAtom)?.feature).toBe("demo");
    const elsewhere = { ...chat("elsewhere", "Elsewhere"), feature: "other" };
    act(() => raiseMentionNotice(store, { ...notice, feature: "other", chat: "elsewhere" }));
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    // The other feature's list arrives after the route lands, as it does from the server.
    await waitFor(() => expect(store.get(screenAtom)?.feature).toBe("other"));
    act(() => store.set(roomListsAtom, (lists) => new Map(lists).set("other", [elsewhere])));
    await waitFor(() => expect(store.get(selectRoomAtom)).toBe("elsewhere"));
    expect(store.get(screenAtom)?.feature).toBe("other");
    expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: "elsewhere" });
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });

  it("is dismissed without opening anything", () => {
    const { store } = seat();
    act(() => raiseMentionNotice(store, notice));
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(store.get(mentionNoticeAtom)).toBeNull();
    expect(store.get(selectRoomAtom)).toBeNull();
  });

  it("goes when its chat is opened another way", () => {
    const { store } = seat();
    act(() => raiseMentionNotice(store, notice));
    act(() => store.set(selectRoomAtom, "review"));
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });

  it("goes when its mention is read elsewhere", () => {
    const { store } = seat();
    act(() => raiseMentionNotice(store, notice));
    expect(screen.getByText(/mentioned you in/)).toBeTruthy();
    act(() =>
      store.set(
        chatMentionsAtom,
        MENTIONS.filter((item) => item.chat !== "review"),
      ),
    );
    expect(store.get(mentionNoticeAtom)).toBeNull();
    expect(screen.queryByText(/mentioned you in/)).toBeNull();
  });

  it("stays while another chat's mention goes", () => {
    const { store } = seat();
    act(() => raiseMentionNotice(store, notice));
    act(() =>
      store.set(
        chatMentionsAtom,
        MENTIONS.filter((item) => item.chat !== "glossary"),
      ),
    );
    expect(store.get(mentionNoticeAtom)).toEqual(notice);
  });

  it("is not shown for a mention that was read before the notice found a host", () => {
    const { store } = seat([]);
    act(() => raiseMentionNotice(store, notice));
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });
});
