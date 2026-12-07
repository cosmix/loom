import { afterEach, expect, it, vi } from "vitest";

import { decodeFrame } from "./frames";
import {
  AnchorKind,
  createPointerSender,
  decodeRelayedPointer,
  encodeGone,
  encodeLeft,
  encodePointer,
  encodeSelection,
  SAMPLE_INTERVAL_MS,
} from "./pointer-frames";

const OWNER = Symbol();
const SAMPLE = {
  kind: AnchorKind.Document,
  key: "doc:product/alpha/index.md",
  offset: 7,
  at: { x: 0.25, y: 0.5 },
};
const SELECTION = {
  kind: AnchorKind.Document,
  start: { key: SAMPLE.key, offset: 2 },
  end: { key: SAMPLE.key, offset: 9 },
};
const SECOND = "concept:product/alpha/index.md#s2";

function setupSender() {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  const register = vi.fn((_id: number, _key: string) => true);
  const send = vi.fn((_frame: Uint8Array) => true);
  const canShare = vi.fn(() => true);
  const joined = vi.fn((_feature: string) => true);
  const sender = createPointerSender({ canShare, joined, register, send });
  // Each move is the mouse further along the same block: x moves, the anchor stays.
  const move = (step: number) =>
    sender.offer(OWNER, "alpha", { ...SAMPLE, at: { x: step / 100, y: 0.5 } });
  return { sender, move, register, send, canShare, joined };
}

afterEach(() => vi.useRealTimers());

/** What each sent frame says: the mouse's step along its block, a range, left or gone. */
function sent(send: ReturnType<typeof setupSender>["send"]): string[] {
  return send.mock.calls.map(([bytes]) => {
    const record = decodeRelayedPointer(Uint8Array.of(0, 0, ...decodeFrame(bytes)!.payload))!;
    if (record.type === "pointer") return `mouse ${Math.round(record.at.x * 100)}`;
    if (record.type !== "selection") return record.type;
    const { start, end } = record;
    return `range ${start.anchor}:${start.offset}-${end.anchor}:${end.offset}`;
  });
}

it("test_pointer_selection_and_gone_round_trip_with_the_relayed_slot", () => {
  const pointer = { kind: AnchorKind.Document, anchor: 0x1234, offset: 300, at: { x: 0.5, y: -2 } };
  const encoded = encodePointer(pointer);
  // x 50 and y -200 hundredths of the anchored character's line height, as i16 LE.
  expect([...encoded]).toEqual([0, 0x34, 0x12, 0xac, 2, 0x32, 0x00, 0x38, 0xff]);
  const relay = Uint8Array.of(0x78, 0x56, ...encoded);
  expect(decodeRelayedPointer(relay)).toEqual({ type: "pointer", ...pointer, slot: 0x5678 });
  expect(decodeRelayedPointer(relay.subarray(0, -1))).toBeNull();
  expect(decodeRelayedPointer(Uint8Array.of(...relay, 0))).toBeNull();

  const range = {
    kind: AnchorKind.Diff,
    start: { anchor: 0x1234, offset: 300 },
    end: { anchor: 0x0201, offset: 65536 },
  };
  const selection = Uint8Array.of(0x78, 0x56, ...encodeSelection(range));
  expect([...encodeSelection(range)]).toEqual([
    0x12, 0x34, 0x12, 0xac, 2, 0x01, 0x02, 0x80, 0x80, 4,
  ]);
  expect(decodeRelayedPointer(selection)).toEqual({ type: "selection", ...range, slot: 0x5678 });
  expect(decodeRelayedPointer(selection.subarray(0, -1))).toBeNull();
  expect(decodeRelayedPointer(Uint8Array.of(...selection, 1))).toBeNull();

  expect([...encodeGone()]).toEqual([3]);
  expect(decodeRelayedPointer(Uint8Array.of(0x78, 0x56, 3))).toEqual({
    type: "gone",
    slot: 0x5678,
  });
  expect(decodeRelayedPointer(Uint8Array.of(0x78, 0x56, 3, 0))).toBeNull();
  expect([...encodeLeft()]).toEqual([4]);
  expect(decodeRelayedPointer(Uint8Array.of(0x78, 0x56, 4))).toEqual({
    type: "left",
    slot: 0x5678,
  });
  // A selection tag on a pointer record, or a pointer tag on a range, is malformed.
  expect(decodeRelayedPointer(Uint8Array.of(0, 0, 0x10, ...encoded.subarray(1)))).toBeNull();
  expect(
    decodeRelayedPointer(Uint8Array.of(0, 0, 2, ...encodeSelection(range).subarray(1))),
  ).toBeNull();
});

it("test_line_positions_travel_as_clamped_hundredths", () => {
  const far = encodePointer({
    kind: AnchorKind.Concept,
    anchor: 1,
    offset: 0,
    at: { x: 999, y: 1e-3 },
  });
  const decoded = decodeRelayedPointer(Uint8Array.of(0, 0, ...far));
  expect(decoded).toMatchObject({
    type: "pointer",
    kind: AnchorKind.Concept,
    at: { x: 327.67, y: 0 },
  });
  expect(() =>
    encodePointer({ kind: AnchorKind.Document, anchor: 1, offset: 0, at: { x: Number.NaN, y: 0 } }),
  ).toThrow(RangeError);
});

it("test_sender_samples_at_8_hz_with_a_leading_and_a_trailing_frame", () => {
  const { move, send, register } = setupSender();
  move(7);
  expect(send).toHaveBeenCalledTimes(1);
  for (let offset = 8; offset <= 17; offset++) {
    vi.advanceTimersByTime(25);
    move(offset);
  }
  // Sent at 0, 125 and 250 ms; the move at 250 ms waits for its trailing frame at 375 ms.
  expect(send).toHaveBeenCalledTimes(3);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(send).toHaveBeenCalledTimes(4);
  expect(sent(send)).toEqual(["mouse 7", "mouse 11", "mouse 16", "mouse 17"]);
  expect(register).toHaveBeenCalledExactlyOnceWith(1, SAMPLE.key);
  move(17);
  vi.advanceTimersByTime(30_000);
  expect(send).toHaveBeenCalledTimes(4);
});

it("test_sender_sends_a_selection_in_its_own_frame_and_clears_it_with_an_empty_range", () => {
  const { sender, move, send } = setupSender();
  move(20);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  move(21);
  // The selection frame went out at once even though the mouse was inside its interval.
  expect(sent(send)).toEqual(["mouse 20", "range 1:2-1:9"]);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(sent(send).at(-1)).toBe("mouse 21");
  sender.offerSelection(OWNER, "alpha", null);
  expect(sent(send).at(-1)).toBe("range 1:2-1:2");
});

it("test_sender_sends_a_selection_across_two_anchors_and_registers_both_first", () => {
  const { sender, send, register } = setupSender();
  const span = { ...SELECTION, end: { key: SECOND, offset: 4 } };
  sender.offerSelection(OWNER, "alpha", span);
  expect(register.mock.calls).toEqual([
    [1, SAMPLE.key],
    [2, SECOND],
  ]);
  expect(register.mock.invocationCallOrder[1]).toBeLessThan(send.mock.invocationCallOrder[0]!);
  expect(sent(send)).toEqual(["range 1:2-2:4"]);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.offerSelection(OWNER, "alpha", null);
  expect(sent(send).at(-1)).toBe("range 1:2-1:2");
});

it("test_sender_says_left_without_withdrawing_the_selection", () => {
  const { sender, move, send } = setupSender();
  move(20);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.left(OWNER, "alpha");
  sender.left(OWNER, "alpha");
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  expect(sent(send)).toEqual(["mouse 20", "range 1:2-1:9", "left"]);
});

it("test_sender_says_gone_once_and_does_not_resurrect_a_queued_selection", () => {
  const { sender, move, send } = setupSender();
  move(20);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  sender.offerSelection(OWNER, "alpha", { ...SELECTION, start: { key: SAMPLE.key, offset: 3 } });
  sender.gone(OWNER, "alpha");
  sender.gone(OWNER, "alpha");
  vi.advanceTimersByTime(200);
  expect(sent(send)).toEqual(["mouse 20", "range 1:2-1:9", "gone"]);
});

it("test_sender_holds_a_sample_until_the_server_has_the_tab_in_the_new_feature", () => {
  const { sender, move, register, send, joined } = setupSender();
  move(7);
  expect(register).toHaveBeenCalledTimes(1);
  // The tab switched features but the server has not processed its "here": ids registered now
  // would be dropped and then believed registered.
  joined.mockReturnValue(false);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.offer(OWNER, "beta", { ...SAMPLE, offset: 9 });
  vi.advanceTimersByTime(500);
  expect(register).toHaveBeenCalledTimes(1);
  expect(send).toHaveBeenCalledTimes(1);
  joined.mockReturnValue(true);
  sender.kick();
  expect(register).toHaveBeenCalledTimes(2);
  expect(register).toHaveBeenLastCalledWith(1, SAMPLE.key);
  expect(register.mock.invocationCallOrder[1]).toBeLessThan(send.mock.invocationCallOrder[1]!);
  expect(send).toHaveBeenCalledTimes(2);
});

it("test_sender_registers_before_first_use_and_after_resync", () => {
  const { move, sender, send, register } = setupSender();
  move(7);
  expect(register.mock.invocationCallOrder[0]).toBeLessThan(send.mock.invocationCallOrder[0]!);
  sender.resync();
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(register).toHaveBeenCalledTimes(2);
  expect(register).toHaveBeenLastCalledWith(1, SAMPLE.key);
  expect(send).toHaveBeenCalledTimes(2);
  expect(register.mock.invocationCallOrder[1]).toBeLessThan(send.mock.invocationCallOrder[1]!);
});

it("test_sender_drops_a_pending_sample_when_sharing_is_disabled", () => {
  const { move, send, canShare } = setupSender();
  move(7);
  move(8);
  canShare.mockReturnValue(false);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  move(9);
  expect(send).toHaveBeenCalledTimes(1);
});

it("test_sender_reuses_anchor_ids_after_the_server_table_fills", () => {
  const { sender, register } = setupSender();
  for (let index = 0; index < 257; index++) {
    sender.offer(OWNER, "alpha", { ...SAMPLE, key: `concept:product/alpha/index.md#${index}` });
    vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  }
  expect(register).toHaveBeenNthCalledWith(256, 256, "concept:product/alpha/index.md#255");
  expect(register).toHaveBeenNthCalledWith(257, 1, "concept:product/alpha/index.md#256");
});

it("test_a_selections_second_anchor_never_reclaims_the_id_of_its_first", () => {
  const { sender, register, send } = setupSender();
  const key = (index: number) => `concept:product/alpha/index.md#${index}`;
  for (let index = 0; index < 256; index++) {
    sender.offer(OWNER, "alpha", { ...SAMPLE, key: key(index) });
    vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  }
  // The table is full and key 0 holds the oldest id; the span's end needs a new one.
  const span = { kind: AnchorKind.Concept, start: { key: key(0), offset: 1 } };
  sender.offerSelection(OWNER, "alpha", { ...span, end: { key: "fresh", offset: 2 } });
  expect(register).toHaveBeenLastCalledWith(2, "fresh");
  expect(sent(send).at(-1)).toBe("range 1:1-2:2");
});

it("test_sender_offers_a_held_selection_and_the_mouse_again_after_resync", () => {
  const { sender, move, send, register } = setupSender();
  move(20);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  expect(sent(send)).toEqual(["mouse 20", "range 1:2-1:9"]);
  // The reconnect made the server forget this tab; it told viewers the pointer was gone.
  sender.resync();
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(sent(send).slice(2).sort()).toEqual(["mouse 20", "range 1:2-1:9"]);
  expect(register).toHaveBeenCalledTimes(2);
});

it("test_sender_offers_nothing_after_resync_for_a_withdrawn_selection_or_a_gone_pointer", () => {
  const { sender, move, send } = setupSender();
  move(20);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  sender.offerSelection(OWNER, "alpha", null);
  sender.gone(OWNER, "alpha");
  const before = send.mock.calls.length;
  sender.resync();
  vi.advanceTimersByTime(1000);
  expect(send).toHaveBeenCalledTimes(before);
});

it("test_a_null_selection_from_an_owner_that_sent_none_withdraws_nothing", () => {
  const { sender, send } = setupSender();
  const other = Symbol();
  sender.offerSelection(OWNER, "alpha", SELECTION);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  // A second overlay whose root holds no selection hears the same selectionchange.
  sender.offerSelection(other, "alpha", null);
  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(sent(send)).toEqual(["range 1:2-1:9"]);
  sender.offerSelection(OWNER, "alpha", null);
  expect(sent(send)).toEqual(["range 1:2-1:9", "range 1:2-1:2"]);
});

it("test_clearing_one_owner_leaves_another_owners_selection_queued", () => {
  const { sender, send, joined } = setupSender();
  const other = Symbol();
  joined.mockReturnValue(false);
  sender.offerSelection(OWNER, "alpha", SELECTION);
  sender.clear(other);
  joined.mockReturnValue(true);
  sender.kick();
  expect(sent(send)).toEqual(["range 1:2-1:9"]);
});
