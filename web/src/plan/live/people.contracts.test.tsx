// Contract for the person card (D10): opened from a person's avatar in the presence bar, it is a
// menu with "Go to", "Follow" and "Mention in chat", and the mention starts the open room's draft.
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { roomDraft, roomDraftsAtom, type RoomTarget } from "@/plan/chat/room-drafts";
import { roomSnapshotAtom } from "@/plan/chat/room-model";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { handlePresenceList } from "./presence-atoms";
import { PresenceBar } from "./presence-bar";

const FEATURE = "alpha";
const PATH = "product/alpha/section_04.md";
const ROOM: RoomTarget = { feature: FEATURE, chat: "room one" };
const ADA = { id: "ada", display_name: "Ada" };

function person(id: string, name: string, slot: number): LivePresenceEntry {
  return {
    person: id,
    name,
    role: "editor",
    slot,
    sharing: false,
    claude: false,
    colour: { hue: slot * 40 },
    location: { kind: "document", path: PATH, editing: false },
    away: false,
  };
}

const room: RoomSnapshot = {
  chat: {
    id: ROOM.chat!,
    name: "Discussion",
    feature: FEATURE,
    state: "idle",
    offer: null,
    people: [ADA],
    started_by: ADA,
    started_at: "2026-12-05T09:00:00Z",
    last_message_at: null,
    last_message: null,
    ended_by: null,
    ended_at: null,
  },
  messages: [],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
};

function setup() {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(projectAtom, {
    checklists: [
      checklistViewSchema.parse({
        ...checklistFixture.checklists[0],
        feature: FEATURE,
        sections: [{ number: "04", name: "Example", written: true, open_questions: 0 }],
      }),
    ],
    standalone: [],
    moves: [],
  });
  store.set(planSocketAtom, fakePlanSocket().socket);
  store.set(roomSnapshotAtom, room);
  store.set(roomDraftsAtom, ROOM, (draft) => ({ ...draft, text: "see the plan" }));
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/alpha/product"]}>
        <PresenceBar feature={FEATURE} />
      </MemoryRouter>
    </Provider>,
  );
  const entries = [person("ada", "Ada", 1), person("bo", "Bo", 2)];
  act(() =>
    handlePresenceList(store, {
      type: "live_presence",
      event: "presence_list",
      feature: FEATURE,
      entries,
    }),
  );
  return store;
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

it("test_person_card_is_a_menu_whose_mention_starts_the_open_rooms_draft", () => {
  const store = setup();
  fireEvent.click(screen.getByRole("button", { name: /^Bo\b/ }));

  const card = screen.getByRole("menu");
  for (const name of ["Go to", "Follow", "Mention in chat"]) {
    expect(within(card).getByRole("menuitem", { name })).toBeTruthy();
  }
  fireEvent.click(within(card).getByRole("menuitem", { name: "Mention in chat" }));
  expect(roomDraft(store.get(roomDraftsAtom), ROOM).text.startsWith("@Bo ")).toBe(true);
});
