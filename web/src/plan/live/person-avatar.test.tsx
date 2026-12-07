import { act, cleanup, render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it } from "vitest";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { hueColour } from "./hue";
import { PresenceAvatar } from "./person-avatar";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

afterEach(cleanup);

const entry = (hue: number): LivePresenceEntry => ({
  person: "p-bo",
  name: "Bo",
  role: "editor",
  slot: 1,
  sharing: false,
  claude: false,
  colour: { hue },
  location: { kind: "page", label: "Product overview" },
  away: false,
});

it("test_a_standalone_avatar_follows_a_recolour_from_the_server", () => {
  const store = createStore();
  store.set(presenceRouteFeatureAtom, "alpha");
  const send = (hue: number) =>
    handlePresenceList(store, {
      type: "live_presence",
      event: "presence_list",
      feature: "alpha",
      entries: [entry(hue)],
    });
  send(120);
  const { container } = render(
    <Provider store={store}>
      <PresenceAvatar feature="alpha" personId="p-bo" name="Bo" />
    </Provider>,
  );
  const ring = () =>
    container
      .querySelector<HTMLElement>(".live-presence-avatar")!
      .style.getPropertyValue("--presence-avatar-colour");
  expect(ring()).toBe(hueColour({ hue: 120 }));
  act(() => send(300));
  expect(ring()).toBe(hueColour({ hue: 300 }));
});
