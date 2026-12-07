import { act, cleanup, render } from "@testing-library/react";
import { createStore, Provider, useAtomValue, useStore } from "jotai";
import { useLayoutEffect } from "react";
import { afterEach, expect, it } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { serverInfoAtom } from "@/plan/state/atoms";

import { roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { useRoomPanel } from "./room-panel-state";
import { roomOf } from "./room-test-kit";
import { screenAtom } from "./screen";
import { chatCollapsedAtom } from "./sheet-state";

afterEach(cleanup);

/** What the follow mirror does in its layout effect when the route lands in beta. */
function Mirror() {
  const store = useStore();
  const feature = useAtomValue(screenAtom)?.feature;
  useLayoutEffect(() => {
    if (feature === "beta") store.set(selectRoomAtom, "beta-room");
  }, [store, feature]);
  return null;
}

function Panel() {
  useRoomPanel(true);
  return <Mirror />;
}

it("test_a_room_selected_as_the_screen_changes_feature_is_not_cleared_with_the_old_one", () => {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(chatCollapsedAtom, false);
  store.set(screenAtom, { feature: "alpha", plan: null });
  store.set(roomSnapshotAtom, roomOf("alpha-room", "alpha"));
  render(
    <Provider store={store}>
      <Panel />
    </Provider>,
  );
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
  const seen: (string | null)[] = [];
  store.sub(selectRoomAtom, () => seen.push(store.get(selectRoomAtom)));
  act(() => store.set(screenAtom, { feature: "beta", plan: null }));
  // The old room's snapshot still names alpha when the effect runs, but the room it saw is gone.
  expect(seen).toEqual(["beta-room"]);
  expect(store.get(selectRoomAtom)).toBe("beta-room");
});
