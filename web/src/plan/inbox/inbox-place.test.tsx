import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { MessageView, RoomSnapshot } from "@/plan/api/schema-rooms";
import { roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { RoomTranscript } from "@/plan/chat/room-transcript";
import { screenAtom } from "@/plan/chat/screen";
import { chatSheetOpenAtom } from "@/plan/chat/sheet-state";
import { demoStore, desktopMedia, renderAt } from "@/plan/header/shell-contracts-kit";
import { serverInfoAtom } from "@/plan/state/atoms";

import { InboxPlace } from "./inbox-place";

const author = { id: "ada", display_name: "Ada" };

function message(id: string, seq: number): MessageView {
  return {
    id,
    seq,
    chat: "room one",
    author,
    text: id,
    attachments: [],
    to_claude: false,
    note: null,
    state: "posted",
    turn: null,
    at: "2026-12-05T09:00:00Z",
  };
}

const room: RoomSnapshot = {
  chat: {
    id: "room one",
    name: "Discussion",
    feature: "demo",
    state: "idle",
    offer: null,
    people: [author],
    started_by: author,
    started_at: "2026-12-05T09:00:00Z",
    last_message_at: null,
    last_message: null,
    ended_by: null,
    ended_at: null,
  },
  messages: [message("Message three", 3), message("Message two", 2), message("Message one", 1)],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
};

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("test_room_url_waits_for_feature_then_reveals_room_and_focuses_message", async () => {
  desktopMedia();
  const store = demoStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
  store.set(screenAtom, { feature: "previous", plan: null });
  renderAt(
    "/f/demo/vision?room=room+one&message=Message+two",
    <>
      <aside className="chat-panel">
        <RoomTranscript room={room} />
      </aside>
      <InboxPlace />
    </>,
    store,
  );

  expect(store.get(selectRoomAtom)).toBeNull();
  act(() => store.set(screenAtom, { feature: "demo", plan: null }));
  expect(store.get(selectRoomAtom)).toBe("room one");
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  act(() => store.set(roomSnapshotAtom, room));
  await waitFor(() => expect(document.activeElement?.textContent).toContain("Message two"));
});

it("test_people_url_opens_the_people_dialog", async () => {
  const store = demoStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
  const fetch = vi
    .fn()
    .mockResolvedValue(Response.json({ people: [], log: [], may_manage: false }));
  vi.stubGlobal("fetch", fetch);
  renderAt("/?people=1", <InboxPlace />, store);
  expect(await screen.findByRole("dialog", { name: "People" })).toBeTruthy();
  expect(fetch.mock.calls[0]?.[0]).toBe("/api/levels");
});
