import { act, cleanup, render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { serverInfoAtom } from "@/plan/state/atoms";

import { roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { useRoomPanel } from "./room-panel-state";
import { roomOf } from "./room-test-kit";
import { screenAtom } from "./screen";
import { chatCollapsedAtom, chatSheetOpenAtom } from "./sheet-state";

afterEach(cleanup);

function Panel({ desktop }: { desktop: boolean }) {
  useRoomPanel(desktop);
  return null;
}

/** A hosted feature with `alpha-room` open, the panel docked and expanded. */
function docked() {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(chatCollapsedAtom, false);
  store.set(screenAtom, { feature: "alpha", plan: null });
  store.set(roomSnapshotAtom, roomOf("alpha-room", "alpha"));
  const view = render(
    <Provider store={store}>
      <Panel desktop />
    </Provider>,
  );
  const layout = (desktop: boolean) =>
    view.rerender(
      <Provider store={store}>
        <Panel desktop={desktop} />
      </Provider>,
    );
  return { store, layout };
}

it("test_the_sheet_does_not_reopen_by_itself_after_the_panel_docked_and_undocked", () => {
  const { store, layout } = docked();
  act(() => layout(false));
  act(() => store.set(chatSheetOpenAtom, true));
  act(() => layout(true));
  expect(store.get(chatSheetOpenAtom)).toBe(false);
  act(() => layout(false));
  expect(store.get(chatSheetOpenAtom)).toBe(false);
});

it("test_the_open_chat_survives_docked_and_sheet_layouts_in_both_directions", () => {
  const { store, layout } = docked();
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
  act(() => layout(false));
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
  act(() => store.set(chatSheetOpenAtom, true));
  act(() => layout(true));
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
  act(() => layout(false));
  act(() => layout(true));
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
});

it("test_a_selection_made_while_the_sheet_is_closed_is_kept_across_the_next_change", () => {
  const { store, layout } = docked();
  act(() => layout(false));
  act(() => store.set(selectRoomAtom, null));
  act(() => store.set(roomSnapshotAtom, roomOf("alpha-room-2", "alpha")));
  act(() => store.set(selectRoomAtom, "alpha-room-2"));
  expect(store.get(selectRoomAtom)).toBe("alpha-room-2");
});

it("test_the_reader_closing_the_sheet_or_collapsing_the_panel_still_clears_the_chat", () => {
  const { store, layout } = docked();
  act(() => store.set(chatCollapsedAtom, true));
  expect(store.get(selectRoomAtom)).toBeNull();
  act(() => store.set(chatCollapsedAtom, false));
  act(() => store.set(selectRoomAtom, "alpha-room"));
  act(() => layout(false));
  act(() => store.set(chatSheetOpenAtom, true));
  expect(store.get(selectRoomAtom)).toBe("alpha-room");
  act(() => store.set(chatSheetOpenAtom, false));
  expect(store.get(selectRoomAtom)).toBeNull();
});
