import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { LiveFollower, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { hueColour } from "./hue";
import { handlePresenceList } from "./presence-atoms";
import { PresenceBar } from "./presence-bar";
import { followerModel } from "./presence-followers";

const FEATURE = "alpha";
const TYPE = "live_presence";

function person(id: string, name: string, hue = 207): LivePresenceEntry {
  return {
    person: id,
    name,
    role: "editor",
    slot: 1,
    sharing: false,
    claude: false,
    colour: { hue },
    location: { kind: "page", label: "Vision" },
    away: false,
  };
}

/** A follower as the server sends them: the person's id and name. */
const who = (id: string, name: string): LiveFollower => ({ person: id, name });

/** You (ada) and the people in `roster`, then the server's list of who follows you. */
function setup(roster: LivePresenceEntry[], followers: LiveFollower[] | null) {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fakePlanSocket().socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/alpha/product"]}>
        <PresenceBar feature={FEATURE} />
      </MemoryRouter>
    </Provider>,
  );
  act(() => {
    const entries = [person("ada", "Ada"), ...roster];
    handlePresenceList(store, { type: TYPE, event: "presence_list", feature: FEATURE, entries });
    if (followers) {
      handlePresenceList(store, { type: TYPE, event: "following", feature: FEATURE, followers });
    }
  });
  return store;
}

const group = () => screen.getByRole("group", { name: /following you/ });
const queryGroup = () => screen.queryByRole("group", { name: /following you/ });
/** What a reader sees: the faces' initials are decoration. */
function seen(element: Element): string {
  const copy = element.cloneNode(true) as Element;
  for (const face of copy.querySelectorAll("[aria-hidden]")) face.remove();
  return copy.textContent ?? "";
}
const avatars = () => group().querySelectorAll<HTMLElement>(".live-presence-avatar");

afterEach(cleanup);

it("test_nobody_following_renders_nothing", () => {
  setup([person("bo", "Bo")], null);
  expect(queryGroup()).toBeNull();
  expect(screen.queryByText(/following/)).toBeNull();
  act(() => cleanup());
  setup([person("bo", "Bo")], []);
  expect(queryGroup()).toBeNull();
});

it("test_hover_lists_each_follower_in_the_servers_order_under_a_heading", async () => {
  setup(
    [person("bo", "Bo", 40), person("dana", "Dana", 300)],
    [who("dana", "Dana"), who("bo", "Bo")],
  );
  expect(group().getAttribute("aria-label")).toBe("2 people following you: Dana, Bo");
  fireEvent.pointerMove(group(), { pointerType: "mouse" });
  await waitFor(() => expect(screen.getByRole("tooltip")).toBeTruthy());
  const tip = screen.getByRole("tooltip");
  expect(within(tip).getByText("Following you")).toBeTruthy();
  const rows = within(tip).getAllByRole("listitem");
  expect(rows.map(seen)).toEqual(["Dana", "Bo"]);
});

it("test_focus_opens_the_same_list_and_the_avatars_wear_each_followers_colour", () => {
  setup(
    [person("bo", "Bo", 40), person("dana", "Dana", 300)],
    [who("bo", "Bo"), who("dana", "Dana")],
  );
  act(() => group().focus());
  expect(within(screen.getByRole("tooltip")).getAllByRole("listitem")).toHaveLength(2);
  const rings = [...avatars()].map((ring) =>
    ring.style.getPropertyValue("--presence-avatar-colour"),
  );
  expect(rings).toEqual([hueColour({ hue: 40 }), hueColour({ hue: 300 })]);
  expect(group().hasAttribute("aria-describedby")).toBe(false);
});

it("test_two_people_who_share_a_name_each_wear_their_own_colour", () => {
  setup([person("a", "Dana", 10), person("b", "Dana", 200)], [who("b", "Dana"), who("a", "Dana")]);
  const rings = [...avatars()].map((ring) =>
    ring.style.getPropertyValue("--presence-avatar-colour"),
  );
  expect(rings).toEqual([hueColour({ hue: 200 }), hueColour({ hue: 10 })]);
});

it("test_one_follower_reads_as_a_sentence_never_as_a_count", () => {
  setup([person("dana", "Dana")], [who("dana", "Dana")]);
  expect(group().getAttribute("aria-label")).toBe("Dana is following you");
  act(() => group().focus());
  expect(seen(screen.getByRole("tooltip"))).toBe("Dana is following you");
  expect(screen.queryByText(/1 following/)).toBeNull();
});

it("test_a_follower_the_roster_does_not_hold_is_still_named", () => {
  setup([], [who("zed", "Zed")]);
  // Only you are here; the bar has nobody else to draw, so the followers still show their names.
  expect(group().getAttribute("aria-label")).toBe("Zed is following you");
});

it("test_a_blank_name_reads_as_someone_and_never_shows_the_id", () => {
  setup([person("nick:9f3a", "")], [who("nick:9f3a", "")]);
  expect(group().getAttribute("aria-label")).toBe("Someone is following you");
  act(() => group().focus());
  const tip = screen.getByRole("tooltip");
  expect(seen(tip)).toBe("Someone is following you");
  expect(document.body.textContent).not.toContain("nick:");
});

it("test_a_blank_name_takes_the_one_the_roster_holds_for_that_person", () => {
  setup([person("bo", "Bo")], [who("bo", "")]);
  expect(group().getAttribute("aria-label")).toBe("Bo is following you");
});

it("test_the_roster_name_wins_over_the_name_in_the_following_message", () => {
  setup([person("bo", "Bo Park")], [who("bo", "Bo")]);
  expect(group().getAttribute("aria-label")).toBe("Bo Park is following you");
  act(() => cleanup());
  // A blank roster name falls back to the one the message carries.
  setup([person("bo", "  ")], [who("bo", "Bo")]);
  expect(group().getAttribute("aria-label")).toBe("Bo is following you");
});

it("test_unnamed_followers_are_counted_beside_the_named_ones", () => {
  setup(
    [person("bo", "Bo"), person("nick:1", "")],
    [who("bo", "Bo"), who("nick:1", ""), who("nick:2", "")],
  );
  expect(group().getAttribute("aria-label")).toBe("3 people following you: Bo and 2 others");
  act(() => group().focus());
  const rows = within(screen.getByRole("tooltip")).getAllByRole("listitem");
  expect(rows.map(seen)).toEqual(["Bo", "2 others"]);

  act(() => cleanup());
  setup([], [who("nick:1", ""), who("nick:2", "")]);
  expect(group().getAttribute("aria-label")).toBe("2 people following you");
  act(() => group().focus());
  const only = within(screen.getByRole("tooltip")).getAllByRole("listitem");
  expect(only.map(seen)).toEqual(["2 people"]);
});

it.each([
  [1, 1, null],
  [2, 2, null],
  [3, 2, "+1"],
  [4, 2, "+2"],
  [6, 2, "+4"],
])("test_%i_followers_show_%i_avatars_then_the_rest_as_a_count", (count, shown, more) => {
  const followers = Array.from({ length: count }, (_, i) => who(`p-${i}`, `Peer ${i}`));
  setup(
    followers.map(({ person: id, name }) => person(id, name)),
    followers,
  );
  expect(avatars()).toHaveLength(shown);
  const chip = group().querySelector(".people-followers-more");
  expect(chip?.textContent ?? null).toBe(more);
  act(() => group().focus());
  // The list names everyone, however many the bar shows; one follower is a sentence, not a list.
  const tip = screen.getByRole("tooltip");
  if (count === 1) expect(seen(tip)).toBe("Peer 0 is following you");
  else expect(within(tip).getAllByRole("listitem")).toHaveLength(count);
});

it("test_the_model_resolves_followers_by_id_and_counts_the_unnamed", () => {
  const roster = [person("a", "Dana", 10), person("b", "Dana", 20), person("c", "Bo", 30)];
  const model = followerModel([who("b", "Dana"), who("c", "Bo"), who("d", "")], roster);
  expect(model.named.map((follower) => [follower.person, follower.entry?.colour.hue])).toEqual([
    ["b", 20],
    ["c", 30],
  ]);
  expect(model.others).toBe(1);
});
