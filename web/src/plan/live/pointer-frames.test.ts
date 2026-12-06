import { afterEach, expect, it, vi } from "vitest";

import { decodeFrame } from "./frames";
import {
  AnchorKind,
  createPointerSender,
  decodeRelayedPointer,
  encodeGone,
  encodePointer,
  encodeSelection,
} from "./pointer-frames";

const OWNER = Symbol();
const SAMPLE = {
  kind: AnchorKind.Document,
  key: "doc:product/alpha/index.md",
  offset: 7,
};

function setupSender() {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  const register = vi.fn((_id: number, _key: string) => true);
  const send = vi.fn((_frame: Uint8Array) => true);
  const canShare = vi.fn(() => true);
  const joined = vi.fn((_feature: string) => true);
  const sender = createPointerSender({ canShare, joined, register, send });
  const move = (offset: number) => sender.offer(OWNER, "alpha", { ...SAMPLE, offset });
  return { sender, move, register, send, canShare, joined };
}

afterEach(() => vi.useRealTimers());

it("test_pointer_selection_and_gone_round_trip_with_the_relayed_slot", () => {
  const pointer = { kind: AnchorKind.Document, anchor: 0x1234, offset: 300 };
  const encoded = encodePointer(pointer);
  expect([...encoded]).toEqual([0, 0x34, 0x12, 0xac, 2]);
  const relay = Uint8Array.of(0x78, 0x56, ...encoded);
  expect(decodeRelayedPointer(relay)).toEqual({ type: "pointer", ...pointer, slot: 0x5678 });
  expect(decodeRelayedPointer(relay.subarray(0, -1))).toBeNull();

  const range = { kind: AnchorKind.Diff, anchor: 0x1234, start: 300, end: 65536 };
  const selection = Uint8Array.of(0x78, 0x56, ...encodeSelection(range));
  expect([...encodeSelection(range)]).toEqual([2, 0x34, 0x12, 0xac, 2, 0x80, 0x80, 4]);
  expect(decodeRelayedPointer(selection)).toEqual({ type: "selection", ...range, slot: 0x5678 });
  expect(decodeRelayedPointer(selection.subarray(0, -1))).toBeNull();
  expect(decodeRelayedPointer(Uint8Array.of(...selection, 1))).toBeNull();

  expect([...encodeGone()]).toEqual([3]);
  expect(decodeRelayedPointer(Uint8Array.of(0x78, 0x56, 3))).toEqual({
    type: "gone",
    slot: 0x5678,
  });
  expect(decodeRelayedPointer(Uint8Array.of(0x78, 0x56, 3, 0))).toBeNull();
});

it("test_sender_samples_at_20_hz_with_a_leading_and_a_trailing_frame", () => {
  const { move, send, register } = setupSender();
  move(7);
  expect(send).toHaveBeenCalledTimes(1);
  for (let offset = 8; offset <= 17; offset++) {
    vi.advanceTimersByTime(10);
    move(offset);
  }
  // Sent at 0, 50 and 100 ms; the move at 100 ms waits for its trailing frame at 150 ms.
  expect(send).toHaveBeenCalledTimes(3);
  vi.advanceTimersByTime(50);
  expect(send).toHaveBeenCalledTimes(4);
  const offsets = send.mock.calls.map(([bytes]) => decodeFrame(bytes)?.payload.at(-1));
  expect(offsets).toEqual([7, 11, 16, 17]);
  expect(register).toHaveBeenCalledExactlyOnceWith(1, SAMPLE.key);
  move(17);
  vi.advanceTimersByTime(30_000);
  expect(send).toHaveBeenCalledTimes(4);
});

it("test_sender_sends_a_selection_in_its_own_frame_and_clears_it_with_an_empty_range", () => {
  const { sender, move, send } = setupSender();
  const range = { ...SAMPLE, offset: 2, selectionEnd: 9 };
  move(20);
  sender.offerSelection(OWNER, "alpha", range);
  move(21);
  const payloads = send.mock.calls.map(([bytes]) => [...decodeFrame(bytes)!.payload]);
  // The selection frame went out at once even though the caret was inside its interval.
  expect(payloads).toEqual([
    [0, 1, 0, 20],
    [0, 1, 0, 2, 9],
  ]);
  vi.advanceTimersByTime(50);
  expect([...decodeFrame(send.mock.lastCall![0])!.payload]).toEqual([0, 1, 0, 21]);
  sender.offerSelection(OWNER, "alpha", null);
  expect([...decodeFrame(send.mock.lastCall![0])!.payload]).toEqual([0, 1, 0, 2, 2]);
});

it("test_sender_says_gone_once_and_does_not_resurrect_a_queued_selection", () => {
  const { sender, move, send } = setupSender();
  move(20);
  vi.advanceTimersByTime(50);
  sender.offerSelection(OWNER, "alpha", { ...SAMPLE, offset: 2, selectionEnd: 9 });
  sender.offerSelection(OWNER, "alpha", { ...SAMPLE, offset: 3, selectionEnd: 9 });
  sender.gone(OWNER, "alpha");
  sender.gone(OWNER, "alpha");
  vi.advanceTimersByTime(200);
  const payloads = send.mock.calls.map(([bytes]) => [...decodeFrame(bytes)!.payload]);
  expect(payloads).toEqual([[0, 1, 0, 20], [0, 1, 0, 2, 9], [3]]);
});

it("test_sender_holds_a_sample_until_the_server_has_the_tab_in_the_new_feature", () => {
  const { sender, move, register, send, joined } = setupSender();
  move(7);
  expect(register).toHaveBeenCalledTimes(1);
  // The tab switched features but the server has not processed its "here": ids registered now
  // would be dropped and then believed registered.
  joined.mockReturnValue(false);
  vi.advanceTimersByTime(50);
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
  vi.advanceTimersByTime(50);
  expect(send).toHaveBeenCalledTimes(1);
  move(8);
  expect(register).toHaveBeenCalledTimes(2);
  expect(register).toHaveBeenLastCalledWith(1, SAMPLE.key);
  expect(register.mock.invocationCallOrder[1]).toBeLessThan(send.mock.invocationCallOrder[1]!);
});

it("test_sender_drops_a_pending_sample_when_sharing_is_disabled", () => {
  const { move, send, canShare } = setupSender();
  move(7);
  move(8);
  canShare.mockReturnValue(false);
  vi.advanceTimersByTime(50);
  move(9);
  expect(send).toHaveBeenCalledTimes(1);
});

it("test_sender_reuses_anchor_ids_after_the_server_table_fills", () => {
  const { sender, register } = setupSender();
  for (let index = 0; index < 257; index++) {
    sender.offer(OWNER, "alpha", { ...SAMPLE, key: `concept:product/alpha/index.md#${index}` });
    vi.advanceTimersByTime(50);
  }
  expect(register).toHaveBeenNthCalledWith(256, 256, "concept:product/alpha/index.md#255");
  expect(register).toHaveBeenNthCalledWith(257, 1, "concept:product/alpha/index.md#256");
});
