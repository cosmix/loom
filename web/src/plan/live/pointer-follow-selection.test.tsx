// A selection is anchored to text offsets, so it does not depend on where the sender's mouse is
// or on the layout the mouse was measured in. A layout change hides a followed person's mouse
// marker until a fresh sample arrives, and never the selection beside it.
import { act, cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { installColumnTestHooks } from "@/plan/concept/reading-column-harness";

import {
  follower,
  LAST,
  markers,
  named,
  OTHER_SLOT,
  setUpPages,
  tint,
} from "./pointer-follow-harness";
import { LAYOUT_SETTLE_MS } from "./pointer-receive";
import { forgetTextLayout } from "./pointer-text-harness";

installColumnTestHooks();

afterEach(() => {
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
});

beforeEach(setUpPages);

/** The width of `characters` characters in the test layout. */
const widthOf = (characters: number) => characters * 10;

it("test_a_follower_sees_the_followed_persons_selection", async () => {
  const { select, text } = await follower();
  select(0, 4);
  const first = text.rectOf(LAST);
  expect(tint()).toEqual({ left: first.left, width: widthOf(4) });
  // With no mouse over the document, the selection shows as the tint alone.
  expect(named()).toEqual([]);
});

it("test_a_viewer_who_is_not_following_sees_the_selection", async () => {
  const { select, text } = await follower({ following: false });
  select(0, 4);
  expect(tint()).toEqual({ left: text.rectOf(LAST).left, width: widthOf(4) });
});

it("test_a_selection_with_a_mouse_shows_for_a_follower_beside_the_mouse_marker", async () => {
  const { mouse, select, spot, text } = await follower();
  mouse(0.5);
  select(0, 4);
  expect(markers()).toEqual([spot(0.5)]);
  expect(tint()).toEqual({ left: text.rectOf(LAST).left, width: widthOf(4) });
});

it("test_a_selection_stays_across_a_layout_change_while_the_mouse_marker_hides", async () => {
  const { view, mouse, select, spot, text } = await follower();
  view([]);
  mouse(0.5);
  select(0, 4);

  view([["o", null]]);
  // The sentence moved down a line under the open summary; the tint moved with its text.
  const moved = text.rectOf(LAST);
  expect(markers()).toEqual([]);
  expect(tint()).toEqual({ left: moved.left, width: widthOf(4) });

  mouse(0.25);
  expect(markers()).toEqual([spot(0.25)]);
  expect(tint()).toEqual({ left: moved.left, width: widthOf(4) });
});

it("test_a_selection_stays_after_the_bound_when_no_fresh_mouse_sample_arrives", async () => {
  const { view, mouse, select, spot } = await follower();
  view([]);
  mouse(0.5);
  select(0, 4);
  vi.useFakeTimers();
  view([["o", null]]);
  expect(tint()).not.toBeNull();
  expect(markers()).toEqual([]);

  act(() => vi.advanceTimersByTime(LAYOUT_SETTLE_MS));
  expect(tint()).not.toBeNull();
  expect(markers()).toEqual([spot(0.5)]);
});

it("test_a_selection_alone_stays_across_a_layout_change", async () => {
  const { view, select } = await follower();
  view([]);
  select(0, 4);
  view([["o", null]]);
  expect(tint()).not.toBeNull();
  expect(markers()).toEqual([]);
});

it("test_a_cleared_selection_leaves_the_mouse_marker_and_removes_the_tint", async () => {
  const { mouse, select, spot } = await follower();
  mouse(0.5);
  select(0, 4);
  expect(tint()).not.toBeNull();
  select(2, 2);
  expect(tint()).toBeNull();
  expect(markers()).toEqual([spot(0.5)]);
});

it("test_a_cleared_selection_is_gone_even_after_a_layout_change", async () => {
  const { view, mouse, select } = await follower();
  view([]);
  mouse(0.5);
  select(0, 4);
  view([["o", null]]);
  select(2, 2);
  expect(tint()).toBeNull();
});

it("test_a_layout_change_keeps_a_bystanders_selection_and_hides_only_the_followed_mouse", async () => {
  const { view, mouse, select } = await follower();
  view([]);
  mouse(0.5);
  mouse(0.75, OTHER_SLOT);
  select(0, 4, OTHER_SLOT);
  view([["o", null]]);
  expect(named()).toEqual(["Cy"]);
  expect(tint()).not.toBeNull();
});
