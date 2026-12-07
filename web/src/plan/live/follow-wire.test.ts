import { expect, it } from "vitest";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import { readView, viewFrame } from "./follow-wire";

const ROUTE = "/f/alpha/source/product/alpha/index.md";
const BASE = { route: ROUTE, mode: "file", editor: false, chat: null };

/** Sends `view` the way a leader does, then reads it the way a follower does after the relay. */
function roundTrip(view: object) {
  const sent = decodeFrame(viewFrame(JSON.stringify(view))!)!;
  const payload = new Uint8Array(2 + sent.payload.length);
  new DataView(payload.buffer).setUint16(0, 7, true);
  payload.set(sent.payload, 2);
  const relayed = new Uint8Array(encodeFrame(FrameKind.View, 0, payload)).buffer;
  return readView(relayed, "alpha");
}

it("test_the_view_span_round_trips", () => {
  const span = {
    anchor: { scope: null, offset: 1000 },
    end: { scope: "diff:after:abc", offset: 12 },
    focus: { scope: "s|o|x", offset: 3 },
  };
  expect(roundTrip({ ...BASE, ...span })).toEqual({ slot: 7, view: { ...BASE, ...span } });
});

it("test_a_view_without_an_end_or_focus_reads_as_neither", () => {
  expect(roundTrip({ ...BASE, anchor: null })?.view).toMatchObject({ end: null, focus: null });
});

it("test_a_view_with_a_malformed_focus_is_dropped", () => {
  const bad = { scope: null, offset: -1 };
  expect(roundTrip({ ...BASE, anchor: null, end: null, focus: bad })).toBeNull();
  expect(roundTrip({ ...BASE, anchor: null, end: { scope: "", offset: 0 } })).toBeNull();
});
