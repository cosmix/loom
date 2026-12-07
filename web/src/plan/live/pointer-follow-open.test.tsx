// A followed person's pointer names the text under their mouse. When their open summaries
// change, the text moves under their still mouse and on the follower's screen alike, so the
// held sample would ride with the old text until their next one. It is hidden until then.
import { act, cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { installColumnTestHooks } from "@/plan/concept/reading-column-harness";
import { openRunsAtom } from "@/plan/concept/view-state";

import {
  DETAIL,
  follower,
  markers,
  named,
  OTHER_SLOT,
  OVERVIEW,
  setUpPages,
} from "./pointer-follow-harness";
import { LAYOUT_SETTLE_MS } from "./pointer-receive";
import { forgetTextLayout } from "./pointer-text-harness";
import { followTargetAtom } from "./presence-atoms";

installColumnTestHooks();

afterEach(() => {
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
});

beforeEach(setUpPages);

it("test_a_mouse_sample_is_hidden_when_the_leader_opens_a_run_until_a_fresh_one_arrives", async () => {
  const { view, mouse, spot } = await follower();
  view([]);
  mouse(0.5);
  expect(markers()).toEqual([spot(0.5)]);

  view([["o", null]]);
  expect(markers()).toEqual([]);
  mouse(0.25);
  expect(markers()).toEqual([spot(0.25)]);
});

it("test_a_mouse_sample_is_hidden_when_the_leader_folds_a_run_until_a_fresh_one_arrives", async () => {
  const { view, mouse, spot } = await follower();
  view([["o", null]]);
  mouse(0.5);
  expect(markers()).toEqual([spot(0.5)]);

  view([]);
  expect(markers()).toEqual([]);
  mouse(0.25);
  expect(markers()).toEqual([spot(0.25)]);
});

it("test_a_hidden_pointer_comes_back_after_the_bound_when_no_fresh_sample_arrives", async () => {
  const { view, mouse, spot } = await follower();
  view([]);
  mouse(0.5);
  vi.useFakeTimers();
  view([["o", null]]);
  expect(markers()).toEqual([]);

  act(() => vi.advanceTimersByTime(LAYOUT_SETTLE_MS - 1));
  expect(markers()).toEqual([]);
  act(() => vi.advanceTimersByTime(1));
  expect(markers()).toEqual([spot(0.5)]);
});

it("test_a_sample_that_arrived_just_before_the_view_frame_is_hidden_no_longer_than_the_bound", async () => {
  const { view, mouse } = await follower();
  view([]);
  vi.useFakeTimers();
  // The leader's re-measure can win the race with its own view frame.
  mouse(0.25);
  view([["o", null]]);
  expect(markers()).toEqual([]);
  act(() => vi.advanceTimersByTime(LAYOUT_SETTLE_MS));
  expect(markers()).toHaveLength(1);
});

it("test_a_layout_change_on_another_page_leaves_the_pointer_in_place", async () => {
  const { store, view, mouse, spot } = await follower();
  view([]);
  mouse(0.5);
  const run = { level: 0 as const, sentenceId: "x", restsOn: [], parent: null };
  act(() => store.set(openRunsAtom(DETAIL), [run]));
  expect(markers()).toEqual([spot(0.5)]);
});

it("test_a_viewer_not_following_keeps_a_pointer_when_their_own_runs_change", async () => {
  const { store, mouse, spot } = await follower({ following: false });
  expect(store.get(followTargetAtom)).toBeNull();
  mouse(0.5);
  const before = spot(0.5);
  expect(markers()).toEqual([before]);
  const run = { level: 0 as const, sentenceId: "o", restsOn: [], parent: null };
  act(() => store.set(openRunsAtom(OVERVIEW), [run]));
  // The sample names the sharer's text, not a place on this viewer's screen: the marker moves
  // with the text it points at, like any marker when the page reflows.
  expect(spot(0.5)).not.toEqual(before);
  expect(markers()).toEqual([spot(0.5)]);
});

it("test_a_layout_change_hides_only_the_followed_persons_pointer", async () => {
  const { view, mouse, spot } = await follower();
  view([]);
  mouse(0.5);
  mouse(0.75, OTHER_SLOT);
  expect(named()).toEqual(["Bo", "Cy"]);

  view([["o", null]]);
  // Cy is not followed: their sample still names their text, which moved here with the run.
  expect(named()).toEqual(["Cy"]);
  expect(markers()).toEqual([spot(0.75)]);
  mouse(0.25);
  expect(named()).toEqual(["Bo", "Cy"]);
  expect(markers()).toEqual([spot(0.25), spot(0.75)]);
});
