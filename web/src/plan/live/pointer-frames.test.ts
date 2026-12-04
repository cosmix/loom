import { afterEach, expect, it, vi } from "vitest";

import { decodeFrame, FrameKind } from "./frames";
import {
  AnchorKind,
  createPointerSender,
  decodeRelayedPointer,
  encodePointer,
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
  const sender = createPointerSender({ canShare, register, send });
  const move = (offset: number) => sender.offer(OWNER, "alpha", { ...SAMPLE, offset });
  return { sender, move, register, send, canShare };
}

afterEach(() => vi.useRealTimers());

it("test_pointer_round_trip_with_relayed_slot_and_multibyte_selection", () => {
  const pointer = { kind: AnchorKind.Diff, anchor: 0x1234, offset: 300, selectionEnd: 65536 };
  const encoded = encodePointer(pointer);
  expect([...encoded]).toEqual([2, 0x34, 0x12, 0xac, 2, 0x80, 0x80, 4]);
  const relay = Uint8Array.of(0x78, 0x56, ...encoded);
  expect(decodeRelayedPointer(relay)).toEqual({ ...pointer, slot: 0x5678 });
  expect(decodeRelayedPointer(relay.subarray(0, -1))).toBeNull();
  expect(decodeRelayedPointer(Uint8Array.of(...relay, 1))).toBeNull();
});

it("test_sender_limits_frames_and_flushes_the_latest_position_once", () => {
  const { move, send, register } = setupSender();
  move(7);
  for (let offset = 8; offset <= 28; offset++) {
    vi.advanceTimersByTime(10);
    move(offset);
  }
  expect(send).toHaveBeenCalledTimes(2);
  vi.advanceTimersByTime(40);
  expect(send).toHaveBeenCalledTimes(3);
  const frame = decodeFrame(send.mock.calls[2]![0]);
  expect(frame?.kind).toBe(FrameKind.Pointer);
  expect(frame && [...frame.payload]).toEqual([0, 1, 0, 28]);
  expect(register).toHaveBeenCalledExactlyOnceWith(1, SAMPLE.key);
  move(28);
  vi.advanceTimersByTime(30_000);
  expect(send).toHaveBeenCalledTimes(3);
});

it("test_sender_registers_before_first_use_and_after_resync", () => {
  const { move, sender, send, register } = setupSender();
  move(7);
  expect(register.mock.invocationCallOrder[0]).toBeLessThan(send.mock.invocationCallOrder[0]!);
  sender.resync();
  vi.advanceTimersByTime(125);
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
  vi.advanceTimersByTime(125);
  move(9);
  expect(send).toHaveBeenCalledTimes(1);
});

it("test_sender_reuses_anchor_ids_after_the_server_table_fills", () => {
  const { sender, register } = setupSender();
  for (let index = 0; index < 257; index++) {
    sender.offer(OWNER, "alpha", { ...SAMPLE, key: `concept:product/alpha/index.md#${index}` });
    vi.advanceTimersByTime(125);
  }
  expect(register).toHaveBeenNthCalledWith(256, 256, "concept:product/alpha/index.md#255");
  expect(register).toHaveBeenNthCalledWith(257, 1, "concept:product/alpha/index.md#256");
});
