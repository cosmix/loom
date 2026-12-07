import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";

import { serverInfoAtom } from "@/plan/state/atoms";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";
import { TreeAvatars } from "./tree-avatars";

const PATH = "product/alpha/section_04.md";

function setup(hosted: boolean) {
  const store = createStore();
  const info = serverInfoSchema.parse(hostedFixture);
  store.set(serverInfoAtom, { ...info, hosted: hosted ? info.hosted : undefined });
  store.set(presenceRouteFeatureAtom, "alpha");
  const entries = ["Ada", "Bo", "Cy", "Dee", "Eve", "Fay"].map((name, i): LivePresenceEntry => ({
    person: name.toLowerCase(),
    name,
    role: "editor",
    slot: i + 1,
    sharing: false,
    claude: false,
    colour: { hue: (i + 1) * 40 },
    away: name === "Bo",
    location: {
      kind: "document",
      path: i < 5 ? PATH : "product/alpha/section_05.md",
      editing: false,
    },
  }));
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "alpha",
    entries,
  });
  render(
    <Provider store={store}>
      <TreeAvatars path={`doc/${PATH}`} />
    </Provider>,
  );
}

afterEach(cleanup);

it("test_caps_tree_avatars_and_names_everyone_on_the_document", () => {
  setup(true);
  const group = screen.getByRole("img", { name: "Here: Ada, Bo, Cy, Dee, Eve" });
  expect(group.querySelectorAll(".live-presence-avatar")).toHaveLength(3);
  expect(within(group).getByText("+2")).toBeTruthy();
  expect(group.querySelectorAll("[data-away]")).toHaveLength(1);
});

it("test_tree_presence_stays_hidden_in_solo_mode", () => {
  setup(false);
  expect(screen.queryByRole("img")).toBeNull();
});
