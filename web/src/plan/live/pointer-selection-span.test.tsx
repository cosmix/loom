// A selection travels as two text positions that can lie in different sentences, and shows on
// each viewer over the text between them that the viewer's page shows: sentence text only, in
// document order, clamped where the viewer has folded an end away.
import { act, cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { installColumnTestHooks } from "@/plan/concept/reading-column-harness";

import {
  ANCHOR,
  CITED,
  FIRST,
  follower,
  LAST,
  markers,
  MIDDLE,
  OTHER_SLOT,
  setUpPages,
  tint,
  tintBoxes,
} from "./pointer-follow-harness";
import { handlePresenceList } from "./presence-atoms";
import { forgetTextLayout } from "./pointer-text-harness";

installColumnTestHooks();

afterEach(() => {
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
});

beforeEach(setUpPages);

it("test_a_selection_across_two_sentences_tints_exactly_that_text", async () => {
  const { span, text } = await follower();
  span([ANCHOR.a, 6], [ANCHOR.o, 8]);
  expect(tintBoxes()).toEqual(
    text.boxesOf([
      [FIRST, 6, FIRST.length],
      [MIDDLE, 0, 8],
    ]),
  );
});

it("test_a_selection_across_every_sentence_skips_the_marks_between_them", async () => {
  const { span, text } = await follower();
  span([ANCHOR.a, 0], [ANCHOR.z, 4]);
  expect(tintBoxes()).toEqual(
    text.boxesOf([
      [FIRST, 0, FIRST.length],
      [MIDDLE, 0, MIDDLE.length],
      [LAST, 0, 4],
    ]),
  );
  expect(document.body.textContent).toContain("no source");
});

it("test_a_selection_received_end_first_tints_the_same_text", async () => {
  const { span, text } = await follower();
  span([ANCHOR.o, 8], [ANCHOR.a, 6]);
  expect(tintBoxes()).toEqual(
    text.boxesOf([
      [FIRST, 6, FIRST.length],
      [MIDDLE, 0, 8],
    ]),
  );
});

it("test_a_follower_and_a_bystander_both_see_a_span", async () => {
  for (const following of [true, false]) {
    const { span, text } = await follower({ following });
    span([ANCHOR.a, 0], [ANCHOR.z, 4], OTHER_SLOT);
    expect(tint()?.left).toBe(text.rectOf(FIRST).left);
    expect(tintBoxes().length).toBeGreaterThan(0);
    cleanup();
    forgetTextLayout();
    vi.restoreAllMocks();
  }
});

it("test_a_viewer_with_a_narrower_column_tints_the_same_characters", async () => {
  const { span, text } = await follower();
  text.relayout({ width: 120 });
  span([ANCHOR.a, 6], [ANCHOR.z, 4]);
  const runs: [string, number, number][] = [
    [FIRST, 6, FIRST.length],
    [MIDDLE, 0, MIDDLE.length],
    [LAST, 0, 4],
  ];
  const boxes = tintBoxes();
  // The sentences wrap over several lines here; the tint follows the same characters.
  expect(new Set(boxes.map((box) => box.top)).size).toBeGreaterThan(3);
  expect(boxes).toEqual(text.boxesOf(runs));
});

it("test_a_run_the_viewer_opened_between_the_ends_is_not_tinted", async () => {
  const { span, text, view } = await follower();
  view([["o", null]]);
  span([ANCHOR.a, 0], [ANCHOR.z, 4]);
  expect(document.body.textContent).toContain(CITED);
  expect(tintBoxes()).toEqual(
    text.boxesOf([
      [FIRST, 0, FIRST.length],
      [LAST, 0, 4],
    ]),
  );
});

it("test_a_selection_from_a_sentence_folded_here_clamps_to_the_text_after_it", async () => {
  const { span, text } = await follower();
  // The sharer selected from inside the cited sentence of the run they opened to the last one.
  span([ANCHOR.x, 2], [ANCHOR.z, 4]);
  expect(document.body.textContent).not.toContain(CITED);
  expect(tintBoxes()).toEqual(text.boxesOf([[LAST, 0, 4]]));
});

it("test_a_selection_ending_in_a_sentence_folded_here_clamps_to_the_text_before_it", async () => {
  const { span, text } = await follower();
  span([ANCHOR.a, 6], [ANCHOR.x, 3]);
  expect(tintBoxes()).toEqual(text.boxesOf([[FIRST, 6, FIRST.length]]));
});

it("test_a_selection_wholly_inside_folded_text_tints_the_sentence_that_holds_it", async () => {
  const { span, text } = await follower();
  span([ANCHOR.x, 2], [ANCHOR.x, 6]);
  expect(tintBoxes()).toEqual(text.boxesOf([[MIDDLE, 0, MIDDLE.length]]));
});

it("test_a_selection_with_an_unknown_end_tints_its_known_sentence_from_the_known_end", async () => {
  const { span, store, text } = await follower();
  handlePresenceList(store, {
    type: "live_presence",
    feature: "demo",
    event: "anchors",
    anchors: [[9, "concept:product/elsewhere.md#q"]],
  });
  span([ANCHOR.a, 6], [9, 2]);
  expect(tintBoxes()).toEqual(text.boxesOf([[FIRST, 6, FIRST.length]]));
});

it("test_the_mouse_leaving_the_document_hides_the_marker_and_keeps_the_selection", async () => {
  const { mouse, span, left } = await follower();
  mouse(0.5);
  span([ANCHOR.a, 0], [ANCHOR.z, 4]);
  expect(markers()).toHaveLength(1);
  const shown = tintBoxes();
  left();
  expect(markers()).toEqual([]);
  expect(tintBoxes()).toEqual(shown);
  mouse(0.25);
  expect(markers()).toHaveLength(1);
  expect(tintBoxes()).toEqual(shown);
});

it("test_gone_removes_the_selection_and_the_marker", async () => {
  const { mouse, span, gone } = await follower();
  mouse(0.5);
  span([ANCHOR.a, 0], [ANCHOR.z, 4]);
  gone();
  expect(markers()).toEqual([]);
  expect(tint()).toBeNull();
});

it("test_a_selection_outlives_a_still_mouse_and_the_30_second_hold", async () => {
  const { mouse, span } = await follower();
  vi.useFakeTimers();
  mouse(0.5);
  span([ANCHOR.a, 0], [ANCHOR.z, 4]);
  act(() => vi.advanceTimersByTime(31_000));
  expect(markers()).toEqual([]);
  expect(tint()).not.toBeNull();
  act(() => vi.advanceTimersByTime(120_000));
  expect(tint()).not.toBeNull();
});

it("test_a_sharer_leaving_the_roster_or_stopping_sharing_removes_the_selection", async () => {
  for (const change of ["leaves", "stops sharing"] as const) {
    const { span, store } = await follower();
    span([ANCHOR.a, 0], [ANCHOR.z, 4], OTHER_SLOT);
    expect(tint()).not.toBeNull();
    const cy = {
      person: "cy",
      name: "Cy",
      slot: OTHER_SLOT,
      role: "editor",
      sharing: change === "leaves",
      claude: false,
      colour: { hue: 200 },
      away: false,
      location: { kind: "page", label: "Product overview" },
    } as const;
    act(() =>
      handlePresenceList(store, {
        type: "live_presence",
        feature: "demo",
        event: "presence_list",
        entries: change === "leaves" ? [] : [cy],
      }),
    );
    expect(tint()).toBeNull();
    cleanup();
    forgetTextLayout();
    vi.restoreAllMocks();
  }
});
