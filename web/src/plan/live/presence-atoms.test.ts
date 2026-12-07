import { createStore } from "jotai/vanilla";
import { expect, it } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { presentPeopleAtom } from "@/plan/members/presence";
import { roleFeatureAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { hueColour, hueInk, hueOfId, hueOfName } from "./hue";
import { toggleFollow } from "./person-actions";
import {
  anchorsByFeatureAtom,
  followersAtom,
  followMoveAtom,
  followTargetAtom,
  handlePresenceList,
  personColour,
  personInk,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
} from "./presence-atoms";

function entry(person: string, index: number, away = false): LivePresenceEntry {
  return {
    person,
    name: person,
    role: "editor",
    slot: index,
    sharing: false,
    claude: false,
    colour: { hue: index * 50, l: 2, c: 0 },
    location: { kind: "page", label: "Product overview" },
    away,
  };
}

it("keeps only the active feature's presence and anchors after navigation", () => {
  const store = createStore();
  store.set(presenceRouteFeatureAtom, "alpha");
  const alpha = {
    type: "live_presence" as const,
    event: "presence_list" as const,
    feature: "alpha",
    entries: [entry("p-bo", 4)],
  };
  handlePresenceList(store, alpha);
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [[2, "doc:alpha/section_01.md"]],
  });
  const betaAnchors = new Map([[3, "doc:beta/index.md"]]);
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "beta",
    anchors: [...betaAnchors],
  });

  store.set(presenceRouteFeatureAtom, "beta");
  expect(store.get(presenceByFeatureAtom).has("alpha")).toBe(false);
  expect(store.get(anchorsByFeatureAtom)).toEqual(new Map([["beta", betaAnchors]]));

  const cy = entry("p-cy", 7);
  handlePresenceList(store, { ...alpha, feature: "beta", entries: [cy] });
  handlePresenceList(store, alpha);
  expect(store.get(presenceByFeatureAtom)).toEqual(new Map([["beta", [cy]]]));

  store.set(presenceRouteFeatureAtom, null);
  handlePresenceList(store, { ...alpha, feature: "beta", entries: [cy] });
  expect(store.get(presenceByFeatureAtom).size).toBe(0);
  expect(store.get(anchorsByFeatureAtom).size).toBe(0);
});

it("test_presence_lists_scope_role_marks_and_keep_away_people", () => {
  const store = createStore();
  store.set(roleFeatureAtom, "alpha");
  const ada = entry("p-ada", 4, true);
  const claude = { ...entry("", 0), claude: true };
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "alpha",
    entries: [ada, claude],
  });
  expect(store.get(presentPeopleAtom)).toEqual(new Set([ada.person]));
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "beta",
    entries: [entry("p-bo", 2)],
  });
  expect(store.get(presentPeopleAtom)).toEqual(new Set([ada.person]));
  expect(store.get(presenceByFeatureAtom).get("alpha")).toEqual([ada, claude]);
  expect(personColour("alpha", ada.person)).toBe(hueColour(ada.colour));
  expect(personInk("alpha", ada.person)).toBe(hueInk(ada.colour));
  // Away from the feature the colour the server last gave them stands; a stranger's comes from
  // the id, at the default steps.
  expect(personColour("beta", ada.person)).toBe(hueColour(ada.colour));
  expect(personColour("beta", "stranger")).toBe(hueColour({ hue: hueOfId("stranger") }));
  // With the name at hand, someone unknown gets the colour the server would start from.
  expect(personColour("beta", "stranger", " Bo Lee ")).toBe(
    hueColour({ hue: hueOfName("bo lee") }),
  );
  expect(personInk("beta", "stranger", "BO LEE")).toBe(hueInk({ hue: hueOfName("bo lee") }));

  store.set(roleFeatureAtom, null);
  expect(store.get(presentPeopleAtom).size).toBe(0);
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "alpha",
    entries: [ada],
  });
  expect(store.get(presentPeopleAtom).size).toBe(0);
});

it("test_presence_events_merge_anchors_and_scope_follow_state", () => {
  const store = createStore();
  store.set(roleFeatureAtom, "alpha");
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [
      [2, "doc:a"],
      [4, "doc:b"],
    ],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [[4, "doc:c"]],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "beta",
    anchors: [[4, "doc:d"]],
  });
  expect(store.get(anchorsByFeatureAtom).get("alpha")).toEqual(
    new Map([
      [2, "doc:a"],
      [4, "doc:c"],
    ]),
  );
  expect(store.get(anchorsByFeatureAtom).get("beta")?.get(4)).toBe("doc:d");

  handlePresenceList(store, {
    type: "live_presence",
    event: "following",
    feature: "alpha",
    followers: [{ person: "ada", name: "Ada" }],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "follow",
    feature: "alpha",
    target: "p-bo",
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "follow",
    feature: "beta",
    target: null,
  });
  expect(store.get(followersAtom)).toEqual({
    count: 1,
    followers: [{ person: "ada", name: "Ada" }],
  });
  expect(store.get(followTargetAtom)).toBe("p-bo");
  store.set(roleFeatureAtom, "beta");
  expect(store.get(followTargetAtom)).toBeNull();
  expect(store.get(followersAtom)).toEqual({ count: 0, followers: [] });
});

const TYPE = "live_presence" as const;

function followingBo() {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, "alpha");
  handlePresenceList(store, { type: TYPE, event: "follow", feature: "alpha", target: "p-bo" });
  const moved = { type: TYPE, event: "follow_moved", feature: "alpha", target: "p-bo" } as const;
  return { store, sent: fake.sent, moved: { ...moved, to_feature: "beta" } as const };
}

it("keeps the follow through the move and follows again once the new presence list lands", () => {
  const { store, sent, moved } = followingBo();
  handlePresenceList(store, moved);
  expect(store.get(followMoveAtom)).toEqual({ target: "p-bo", feature: "beta" });

  store.set(presenceRouteFeatureAtom, "beta");
  expect(store.get(followTargetAtom)).toBe("p-bo");
  expect(sent).toEqual([]);

  const entries = [entry("p-bo", 4)];
  const list = { type: TYPE, event: "presence_list", feature: "beta", entries } as const;
  handlePresenceList(store, list);
  expect(sent).toEqual([{ type: TYPE, command: "follow", target: "p-bo" }]);
  expect(store.get(followMoveAtom)).toBeNull();
  handlePresenceList(store, list);
  expect(sent).toHaveLength(1);
});

it("ignores the old target's move while a request to follow someone else is unanswered", () => {
  const { store, sent, moved } = followingBo();
  toggleFollow(store, "p-cy");
  expect(sent).toEqual([{ type: TYPE, command: "follow", target: "p-cy" }]);
  handlePresenceList(store, moved);
  expect(store.get(followMoveAtom)).toBeNull();

  handlePresenceList(store, { type: TYPE, event: "follow", feature: "alpha", target: "p-cy" });
  handlePresenceList(store, moved);
  expect(store.get(followMoveAtom)).toBeNull();
  expect(store.get(followTargetAtom)).toBe("p-cy");
  handlePresenceList(store, { ...moved, target: "p-cy" });
  expect(store.get(followMoveAtom)).toEqual({ target: "p-cy", feature: "beta" });
});

it("takes a move of the person a pending follow request names", () => {
  const { store, sent, moved } = followingBo();
  handlePresenceList(store, moved);
  store.set(presenceRouteFeatureAtom, "beta");
  handlePresenceList(store, { type: TYPE, event: "presence_list", feature: "beta", entries: [] });
  expect(sent).toEqual([{ type: TYPE, command: "follow", target: "p-bo" }]);
  handlePresenceList(store, { ...moved, feature: "beta", to_feature: "gamma" });
  expect(store.get(followMoveAtom)).toEqual({ target: "p-bo", feature: "gamma" });
});

it("ends the follow without a move when the server clears it", () => {
  const { store, moved } = followingBo();
  handlePresenceList(store, { type: TYPE, event: "follow", feature: "alpha", target: null });
  handlePresenceList(store, moved);
  expect(store.get(followMoveAtom)).toBeNull();
  store.set(presenceRouteFeatureAtom, "beta");
  expect(store.get(followTargetAtom)).toBeNull();
});

it("clears the follow when the route lands in a feature other than the move's", () => {
  const { store, moved } = followingBo();
  handlePresenceList(store, moved);
  store.set(presenceRouteFeatureAtom, "gamma");
  expect(store.get(followTargetAtom)).toBeNull();
  expect(store.get(followMoveAtom)).toBeNull();
});

it("ignores a move of someone who is not the followed person", () => {
  const { store, moved } = followingBo();
  handlePresenceList(store, { ...moved, target: "p-cy" });
  expect(store.get(followMoveAtom)).toBeNull();
});
