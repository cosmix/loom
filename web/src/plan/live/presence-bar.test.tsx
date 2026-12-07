import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { roomDraft, roomDraftsAtom } from "@/plan/chat/room-drafts";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { CLAUDE_COLOUR, hueColour } from "./hue";
import { followTargetAtom, handlePresenceList } from "./presence-atoms";
import { PresenceBar } from "./presence-bar";

const FEATURE = "alpha";
const TYPE = "live_presence";
const PATH = "product/alpha/section_04.md";
const PLACE = "Section 04: Example";

function person(
  person: string,
  name: string,
  patch: Partial<LivePresenceEntry> = {},
): LivePresenceEntry {
  return {
    person,
    name,
    role: "editor",
    slot: 1,
    sharing: false,
    claude: false,
    colour: { hue: 207 },
    location: { kind: "document", path: PATH, editing: false },
    away: false,
    ...patch,
  };
}

function RoutePath() {
  const { pathname } = useLocation();
  return <div data-testid="route">{pathname}</div>;
}

function setup(entries: LivePresenceEntry[], placement?: "cluster" | "row") {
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
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/alpha/product"]}>
        <PresenceBar feature={FEATURE} placement={placement} />
        <RoutePath />
      </MemoryRouter>
    </Provider>,
  );
  act(() =>
    handlePresenceList(store, { type: TYPE, event: "presence_list", feature: FEATURE, entries }),
  );
  return { store, ...fake };
}

/**
 * The name of each row: its trigger carries it, so the row repeats none (a row with no trigger,
 * your own in the full list, is labelled itself).
 */
const labels = (root: HTMLElement) =>
  within(root)
    .getAllByRole("listitem")
    .map((item) => {
      const own = item.getAttribute("aria-label");
      if (item.querySelector("button, [role=img]")) expect(own).toBeNull();
      return own ?? item.querySelector("[aria-label]")?.getAttribute("aria-label") ?? null;
    });

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

it("test_stack_collapses_past_its_room_and_the_full_list_reaches_everyone_else", () => {
  const others = Array.from({ length: 9 }, (_, i) => person(`peer-${i}`, `Peer ${i}`));
  setup([others[0]!, person("ada", "Ada"), ...others.slice(1)]);
  const names = others.map(({ name }) => `${name}, Editor, ${PLACE}`);

  // The cluster holds three places: two avatars, then the count of the rest. You are in neither.
  expect(labels(screen.getByRole("list", { name: "People here" }))).toEqual(names.slice(0, 2));
  fireEvent.click(screen.getByRole("button", { name: /^\+7 more people/ }));
  const roster = screen.getByRole("dialog", { name: "All people here" });
  expect(within(roster).getByText("9 others here")).toBeTruthy();
  expect(labels(roster)).toEqual(names);

  // Someone only the full list shows still opens their card from it.
  fireEvent.click(within(roster).getByRole("button", { name: names[8]! }));
  expect(screen.getByRole("menu", { name: "Actions for Peer 8" })).toBeTruthy();
});

it("test_the_narrow_row_holds_more_avatars_than_the_cluster", () => {
  const people = Array.from({ length: 10 }, (_, i) => person(`p-${i}`, `P${i}`));
  setup(people, "row");
  expect(labels(screen.getByRole("list", { name: "People here" }))).toHaveLength(7);
  expect(screen.getByRole("button", { name: /^\+3 more people/ })).toBeTruthy();
});

it("test_avatar_wears_the_server_colour_as_a_ring_and_dashes_when_away", () => {
  const away = new Date(2026, 11, 4, 14, 2).getTime();
  setup([
    person("bo", "Bo", {
      role: "commenter",
      colour: { hue: 128, l: 2, c: 0 },
      location: { kind: "document", path: PATH, editing: true },
      away: true,
      away_since_ms: away,
    }),
  ]);
  const name = `Bo, Commenter, ${PLACE} (editing), away since 14:02`;
  const item = screen.getByRole("button", { name }).closest("li")!;
  const avatar = item.querySelector<HTMLElement>(".live-presence-avatar")!;
  expect(avatar.style.getPropertyValue("--presence-avatar-colour")).toBe(
    hueColour({ hue: 128, l: 2, c: 0 }),
  );
  expect(avatar.style.getPropertyValue("--people-ring")).toBe("2px");
  expect(avatar.hasAttribute("data-away")).toBe(true);

  act(() => within(item).getByRole("button", { name }).focus());
  const tooltip = screen.getByRole("tooltip").textContent;
  expect(tooltip).toContain(`Editing ${PLACE}`);
  expect(tooltip).toContain("Away since 14:02");
});

it("test_person_card_is_a_keyboard_menu_that_follows_and_returns_focus", async () => {
  const { sent, store } = setup([person("bo", "Bo")]);
  const avatar = screen.getByRole("button", { name: `Bo, Editor, ${PLACE}` });
  expect(avatar.getAttribute("aria-haspopup")).toBe("menu");
  act(() => avatar.focus());
  fireEvent.keyDown(avatar, { key: "Enter" });

  const card = screen.getByRole("menu", { name: "Actions for Bo" });
  const items = within(card).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent)).toEqual(["Go to", "Follow", "Mention in chat"]);
  expect(document.activeElement).toBe(items[0]);
  // Radix moves the roving focus on the next task.
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  await waitFor(() => expect(document.activeElement).toBe(items[1]));
  fireEvent.click(items[1]!);
  expect(sent).toContainEqual({ type: TYPE, command: "follow", target: "bo" });
  await waitFor(() => expect(document.activeElement).toBe(avatar));

  act(() => store.set(followTargetAtom, "bo"));
  fireEvent.click(avatar);
  const stop = screen.getByRole("menuitem", { name: "Stop following" });
  fireEvent.click(stop);
  expect(sent.at(-1)).toEqual({ type: TYPE, command: "follow", target: null });
  expect(store.get(followTargetAtom)).toBeNull();

  fireEvent.click(avatar);
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => expect(document.activeElement).toBe(avatar));
});

it("test_go_to_opens_the_place_the_person_reads", () => {
  setup([
    person("bo", "Bo", {
      location: { kind: "document", path: PATH, editing: false, summary: true },
    }),
  ]);
  fireEvent.click(screen.getByRole("button", { name: `Bo, Editor, ${PLACE}` }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Go to" }));
  expect(screen.getByTestId("route").textContent).toBe("/f/alpha/product/section_04");
});

it("test_mention_without_an_open_chat_starts_a_new_chats_draft", async () => {
  const { store } = setup([person("bo", "Bo", { avatar: "https://images.example.test/bo.png" })]);
  const avatar = screen.getByRole("button", { name: `Bo, Editor, ${PLACE}` });
  fireEvent.click(avatar);
  fireEvent.click(screen.getByRole("menuitem", { name: "Mention in chat" }));

  const draft = roomDraft(store.get(roomDraftsAtom), { feature: FEATURE, chat: null });
  expect(draft.text).toBe("@Bo ");
  expect(draft.mentions.map(({ id }) => id)).toEqual(["bo"]);
  expect(store.get(focusComposerAtom)).toBe(true);
  expect(screen.queryByRole("menu")).toBeNull();
  // The composer asked for focus; closing the card must not pull it back to the avatar.
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(document.activeElement).not.toBe(avatar);
});

it("test_viewers_are_not_offered_a_mention", () => {
  const { store } = setup([person("bo", "Bo")]);
  act(() => store.set(featureRolesAtom, new Map([[FEATURE, "viewer"]])));
  fireEvent.click(screen.getByRole("button", { name: `Bo, Editor, ${PLACE}` }));
  expect(screen.queryByRole("menuitem", { name: "Mention in chat" })).toBeNull();
  expect(screen.getByRole("menuitem", { name: "Follow" })).toBeTruthy();
});

it("test_claude_uses_the_logo_and_can_be_visited", () => {
  setup([
    person("", "Ignored", {
      claude: true,
      colour: { hue: 41 },
      location: { kind: "page", label: "Vision" },
    }),
  ]);
  const claude = screen.getByRole("button", { name: "Claude, Vision" });
  const logo = claude.querySelector("svg");
  expect(logo?.querySelector("path")).toBeTruthy();
  expect(logo?.parentElement?.style.getPropertyValue("--presence-avatar-colour")).toBe(
    CLAUDE_COLOUR,
  );
  fireEvent.click(claude);
  const actions = within(screen.getByRole("menu", { name: "Actions for Claude" }));
  expect(actions.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Go to"]);
  fireEvent.click(actions.getByRole("menuitem", { name: "Go to" }));
  expect(screen.getByTestId("route").textContent).toBe("/f/alpha/vision");
});

it("test_you_appear_once_in_the_header_and_not_in_the_stack", () => {
  setup([person("ada", "Ada"), person("bo", "Bo")]);
  const stack = screen.getByRole("list", { name: "People here" });
  expect(labels(stack)).toEqual([`Bo, Editor, ${PLACE}`]);
  expect(screen.queryByRole("img", { name: /^Ada,/ })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Ada,/ })).toBeNull();
});

it("test_the_bar_is_empty_when_nobody_else_is_here", () => {
  setup([person("ada", "Ada")]);
  expect(screen.queryByRole("list", { name: "People here" })).toBeNull();
});

it("test_followers_names_show_when_the_count_is_focused", () => {
  const { store } = setup([person("ada", "Ada"), person("bo", "Bo")]);
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "following",
      feature: FEATURE,
      count: 2,
      names: ["Bo", "Cy"],
    }),
  );
  const followers = screen.getByText("2 following");
  expect(followers.textContent).toBe("2 following: Bo, Cy");
  expect(followers.hasAttribute("role")).toBe(false);
  expect(followers.hasAttribute("aria-label")).toBe(false);
  act(() => followers.focus());
  expect(screen.getByRole("tooltip").textContent).toBe("Bo, Cy");
});

it("test_tooltips_stay_visual_so_nobody_is_announced_twice", () => {
  const { store } = setup([person("ada", "Ada"), person("bo", "Bo")]);
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "following",
      feature: FEATURE,
      count: 1,
      names: ["Bo"],
    }),
  );
  const focused = [
    screen.getByRole("button", { name: `Bo, Editor, ${PLACE}` }),
    screen.getByText("1 following"),
  ];
  for (const element of focused) {
    act(() => element.focus());
    // The tooltip is open, and the focused control does not point at the hidden copy of it.
    expect(screen.getByRole("tooltip")).toBeTruthy();
    expect(element.hasAttribute("aria-describedby")).toBe(false);
    act(() => element.blur());
  }
});

it.each(["focus", "visibilitychange"])(
  "claims the tab before publishing its view on %s",
  (event) => {
    const visibility = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
    const time = vi.spyOn(performance, "now").mockReturnValue(0);
    const { sent, send, sendBinary, store } = setup([person("ada", "Ada")]);
    act(() =>
      handlePresenceList(store, {
        type: TYPE,
        event: "following",
        feature: FEATURE,
        count: 1,
        names: ["Bo"],
      }),
    );
    expect(sendBinary).toHaveBeenCalledTimes(1);
    sendBinary.mockClear();
    if (event === "visibilitychange") {
      visibility.mockReturnValue(true);
      fireEvent(document, new Event(event));
      visibility.mockReturnValue(false);
    }
    const target = event === "focus" ? window : document;
    time.mockReturnValue(125);
    fireEvent(target, new Event(event));
    expect(sent.at(-1)).toMatchObject({ command: "here", hidden: false, input: true });
    expect(sendBinary).toHaveBeenCalledTimes(1);
    expect(send.mock.invocationCallOrder.at(-1)).toBeLessThan(
      sendBinary.mock.invocationCallOrder[0]!,
    );
  },
);
