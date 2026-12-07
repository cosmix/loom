// What a reader's selection sends: its two ends in document order, each under the anchor of
// the text it lies in, so a selection over several sentences travels and shows on another
// viewer over the same characters at any width.
import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { installColumnTestHooks } from "@/plan/concept/reading-column-harness";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import { decodeRelayedPointer, encodeSelection, SAMPLE_INTERVAL_MS } from "./pointer-frames";
import {
  CITED,
  FIRST,
  follower,
  LAST,
  LEADER_SLOT,
  MIDDLE,
  setUpPages,
  tint,
  tintBoxes,
} from "./pointer-follow-harness";
import { forgetTextLayout } from "./pointer-text-harness";
import { handlePresenceList } from "./presence-atoms";

installColumnTestHooks();

afterEach(() => {
  document.getSelection()?.removeAllRanges();
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
});

beforeEach(setUpPages);

/** The text node holding `text` in the reading column. */
function textNode(text: string): Text {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.textContent === text) return node as Text;
  }
  throw new Error(`No text node ${text}`);
}

/** Select from `anchor` to `focus`, each `[text, offset]`, the way a drag does. */
function drag(anchor: [string, number], focus: [string, number]) {
  const selection = document.getSelection()!;
  selection.setBaseAndExtent(textNode(anchor[0]), anchor[1], textNode(focus[0]), focus[1]);
  fireEvent(document, new Event("selectionchange"));
}

type Harness = Awaited<ReturnType<typeof follower>>;

/** The last selection the viewer sent, with each local anchor id named by its key. */
function lastSent({ fake }: Harness) {
  const keys = new Map<number, string>();
  for (const message of fake.sent) {
    if (message.type === "live_presence" && message.command === "anchor") {
      keys.set(message.id, message.key);
    }
  }
  const frames = fake.sendBinary.mock.calls.map(([bytes]) => decodeFrame(bytes)!.payload);
  const record = decodeRelayedPointer(Uint8Array.of(0, 0, ...frames.at(-1)!));
  if (record?.type !== "selection") throw new Error("No selection was sent");
  return { record, start: keys.get(record.start.anchor), end: keys.get(record.end.anchor) };
}

/** Relay the last sent selection back as the leader's, under ids this viewer was told. */
function relayBack(harness: Harness) {
  const { record, start, end } = lastSent(harness);
  const anchors: [number, string][] = [
    [100, start!],
    [101, end!],
  ];
  act(() =>
    handlePresenceList(harness.store, {
      type: "live_presence",
      feature: "demo",
      event: "anchors",
      anchors,
    }),
  );
  const body = encodeSelection({
    kind: record.kind,
    start: { anchor: 100, offset: record.start.offset },
    end: { anchor: 101, offset: record.end.offset },
  });
  const frame = encodeFrame(FrameKind.Pointer, 0, Uint8Array.of(LEADER_SLOT, 0, ...body));
  harness.fake.receiveBinary(frame.buffer as ArrayBuffer);
}

const keyOf = (id: string) => expect.stringMatching(new RegExp(`^concept:.*#${id}$`));

it("test_a_selection_across_two_sentences_is_sent_with_both_ends", async () => {
  const harness = await follower();
  harness.share();
  drag([FIRST, 6], [LAST, 4]);
  const { record, start, end } = lastSent(harness);
  expect(start).toEqual(keyOf("a"));
  expect(end).toEqual(keyOf("z"));
  expect([record.start.offset, record.end.offset]).toEqual([6, 4]);
});

it("test_a_backwards_selection_is_sent_in_document_order", async () => {
  const harness = await follower();
  harness.share();
  drag([LAST, 4], [FIRST, 6]);
  const { record, start, end } = lastSent(harness);
  expect([start, end]).toEqual([keyOf("a"), keyOf("z")]);
  expect([record.start.offset, record.end.offset]).toEqual([6, 4]);
});

it("test_a_selection_starting_outside_sentence_text_clamps_to_the_next_sentence", async () => {
  const harness = await follower();
  harness.share();
  // "no source" is the first sentence's tail, not sentence text.
  drag(["no source", 2], [LAST, 4]);
  const { record, start } = lastSent(harness);
  expect(start).toEqual(keyOf("o"));
  expect(record.start.offset).toBe(0);
});

it("test_a_sent_span_shows_on_a_narrower_viewer_over_the_same_characters", async () => {
  const harness = await follower();
  harness.share();
  drag([FIRST, 6], [LAST, 4]);
  document.getSelection()!.removeAllRanges();
  harness.text.relayout({ width: 120 });
  relayBack(harness);
  const boxes = tintBoxes();
  expect(new Set(boxes.map((box) => box.top)).size).toBeGreaterThan(3);
  expect(boxes).toEqual(
    harness.text.boxesOf([
      [FIRST, 6, FIRST.length],
      [MIDDLE, 0, MIDDLE.length],
      [LAST, 0, 4],
    ]),
  );
});

it("test_a_selection_inside_an_opened_run_travels_with_its_cited_anchor", async () => {
  const harness = await follower();
  harness.view([["o", null]]);
  harness.share();
  drag([CITED, 2], [LAST, 4]);
  const { start, end } = lastSent(harness);
  expect(start).toMatch(/^concept:product\/demo\/detail\.md#x$/);
  expect(end).toEqual(keyOf("z"));
  document.getSelection()!.removeAllRanges();
  relayBack(harness);
  expect(tintBoxes()).toEqual(
    harness.text.boxesOf([
      [CITED, 2, CITED.length],
      [LAST, 0, 4],
    ]),
  );
});

it("test_collapsing_the_selection_withdraws_it", async () => {
  const harness = await follower();
  harness.share();
  drag([FIRST, 6], [LAST, 4]);
  relayBack(harness);
  expect(tint()).not.toBeNull();
  const text = textNode(FIRST);
  document.getSelection()!.setBaseAndExtent(text, 3, text, 3);
  fireEvent(document, new Event("selectionchange"));
  // The withdrawal waits out the interval since the selection went out.
  await act(() => new Promise((done) => setTimeout(done, SAMPLE_INTERVAL_MS + 20)));
  const { record } = lastSent(harness);
  expect(record.start).toEqual(record.end);
});
