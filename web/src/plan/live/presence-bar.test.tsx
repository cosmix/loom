import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { handlePresenceList, showOthersPointersAtom } from "./presence-atoms";
import { PresenceBar } from "./presence-bar";

const FEATURE = "alpha";
const TYPE = "live_presence";
const PATH = "product/alpha/section_04.md";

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
    colour: { index: 4 },
    location: { kind: "document", path: PATH, editing: false },
    away: false,
    ...patch,
  };
}

function RoutePath() {
  const { pathname } = useLocation();
  return <div data-testid="route">{pathname}</div>;
}

function setup(entries: LivePresenceEntry[]) {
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
        <PresenceBar feature={FEATURE} />
        <RoutePath />
      </MemoryRouter>
    </Provider>,
  );
  act(() =>
    handlePresenceList(store, { type: TYPE, event: "presence_list", feature: FEATURE, entries }),
  );
  return { store, ...fake };
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

it("test_orders_own_first_then_arrival_and_opens_full_list", () => {
  const others = Array.from({ length: 9 }, (_, i) => person(`peer-${i}`, `Peer ${i}`));
  setup([others[0]!, person("ada", "Ada"), ...others.slice(1)]);
  const names = ["Ada", ...others.map(({ name }) => name)].map(
    (name) => `${name}, Editor, section_04.md`,
  );
  const list = screen.getByRole("list", { name: "People here" });
  expect(
    within(list)
      .getAllByRole("listitem")
      .map((item) => item.getAttribute("aria-label")),
  ).toEqual(names.slice(0, 8));

  fireEvent.click(screen.getByRole("button", { name: /^\+2 more people/ }));
  const roster = screen.getByRole("dialog", { name: "All people here" });
  expect(
    within(roster)
      .getAllByRole("listitem")
      .map((item) => item.getAttribute("aria-label")),
  ).toEqual(names);
});

it("test_away_avatar_dims_and_focus_card_names_role_location_and_time", () => {
  const away = new Date(2026, 11, 4, 14, 2).getTime();
  setup([
    person("bo", "Bo", {
      role: "commenter",
      location: { kind: "document", path: PATH, editing: true },
      away: true,
      away_since_ms: away,
    }),
  ]);
  const name = "Bo, Commenter, section_04.md (editing), away since 14:02";
  const item = screen.getByRole("listitem", { name });
  expect(item.querySelector("[data-away]")).toBeTruthy();
  act(() => within(item).getByRole("button", { name }).focus());
  expect(screen.getByRole("tooltip").textContent).toContain("away since 14:02");
});

it("test_focused_avatar_opens_keyboard_actions_for_follow_and_go_to", () => {
  const { sent } = setup([
    person("bo", "Bo", {
      location: { kind: "document", path: PATH, editing: false, summary: true },
    }),
  ]);
  const avatar = screen.getByRole("button", { name: "Bo, Editor, section_04 summary" });
  expect(avatar.tabIndex).toBe(0);
  act(() => avatar.focus());
  fireEvent.click(document.activeElement!, { detail: 0 });
  const actions = screen.getByRole("dialog", { name: "Actions for Bo" });
  const goTo = within(actions).getByRole("button", { name: "Go to" });
  const follow = within(actions).getByRole("button", { name: "Follow" });
  expect(document.activeElement).toBe(goTo);
  expect(follow.tabIndex).toBe(0);
  act(() => follow.focus());
  fireEvent.click(document.activeElement!, { detail: 0 });
  expect(sent).toContainEqual({ type: TYPE, command: "follow", target: "bo" });

  act(() => avatar.focus());
  fireEvent.click(document.activeElement!, { detail: 0 });
  fireEvent.click(document.activeElement!, { detail: 0 });
  expect(screen.getByTestId("route").textContent).toBe("/f/alpha/product/section_04");
});

it("test_claude_uses_the_logo_and_can_be_visited", () => {
  setup([
    person("", "Ignored", {
      claude: true,
      colour: { index: 0 },
      location: { kind: "page", label: "Vision" },
    }),
  ]);
  const claude = screen.getByRole("button", { name: /^Claude,/ });
  const logo = claude.querySelector("svg");
  expect(logo?.querySelector("path")).toBeTruthy();
  expect(logo?.parentElement?.style.getPropertyValue("--presence-avatar-colour")).toBe(
    "var(--live-colour-0)",
  );
  fireEvent.click(claude);
  const actions = within(screen.getByRole("dialog", { name: "Actions for Claude" }));
  expect(actions.queryByRole("button", { name: "Follow" })).toBeNull();
  fireEvent.click(actions.getByRole("button", { name: "Go to" }));
  expect(screen.getByTestId("route").textContent).toBe("/f/alpha/vision");
});

it("test_followers_names_show_when_the_count_is_focused", () => {
  const { store } = setup([person("ada", "Ada")]);
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "following",
      feature: FEATURE,
      count: 2,
      names: ["Bo", "Cy"],
    }),
  );
  const own = screen.getByRole("listitem", { name: /^Ada,/ });
  expect(within(own).queryByRole("button")).toBeNull();
  act(() => within(own).getByText("2 following").focus());
  expect(screen.getByRole("tooltip").textContent).toBe("Bo, Cy");
});

it("names followers before the count receives focus", () => {
  const { store } = setup([person("ada", "Ada")]);
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "following",
      feature: FEATURE,
      count: 2,
      names: ["Bo", "Cy"],
    }),
  );
  expect(screen.getByRole("group", { name: "2 following, Bo, Cy" })).toBeTruthy();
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

it("test_share_pointer_toggle_sends_command_and_others_toggle_is_local", () => {
  const { sent, store } = setup([]);
  fireEvent.click(screen.getByRole("button", { name: "Pointer settings" }));
  const preferences = within(screen.getByRole("dialog", { name: "Pointer settings" }));
  sent.length = 0;
  const shareCommands = () =>
    sent.filter((frame) => frame.type === TYPE && frame.command === "share_pointer");
  fireEvent.click(preferences.getByRole("checkbox", { name: "Show others' pointers" }));
  expect(store.get(showOthersPointersAtom)).toBe(false);
  expect(shareCommands()).toEqual([]);

  fireEvent.click(preferences.getByRole("checkbox", { name: "Share my pointer" }));
  expect(shareCommands()).toEqual([{ type: TYPE, command: "share_pointer", on: false }]);
});
