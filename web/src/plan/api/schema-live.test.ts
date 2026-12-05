import { describe, expect, it } from "vitest";
import opened from "@/plan/api/fixtures/live-opened.json";
import { decodeFrame, encodeFrame, FrameKind } from "@/plan/live/frames";
import {
  LIVE_COMMANDS,
  LIVE_EVENTS,
  liveCommandSchema,
  liveMessageSchema,
  socketCommandSchema,
  socketMessageSchema,
} from "@/plan/api/schema";

describe("live wire schemas", () => {
  const messages = [
    opened,
    { type: "live", event: "edit_refused", channel: 3, reason: "too_large" },
    { type: "live", event: "role_changed", feature: "f", role: "viewer" },
    { type: "live", event: "refused", path: opened.path, reason: "missing" },
    { type: "live", event: "ack", channel: 65535, state_vector: "AA==" },
  ];

  it.each(messages)("test_parse_$event", (message) => {
    expect(socketMessageSchema.parse(message)).toEqual(message);
    expect(socketMessageSchema.safeParse({ ...message, extra: true }).success).toBe(false);
  });

  const commands = [
    { type: "live", command: "open", path: opened.path },
    { type: "live", command: "close", channel: 0 },
  ];

  it.each(commands)("test_parse_$command", (command) => {
    expect(socketCommandSchema.parse(command)).toEqual(command);
    expect(socketCommandSchema.safeParse({ ...command, extra: true }).success).toBe(false);
  });

  it.each([-1, 0.5, 65536])("test_reject_channel_%s", (channel) => {
    expect(socketMessageSchema.safeParse({ ...opened, channel }).success).toBe(false);
    expect(socketCommandSchema.safeParse({ type: "live", command: "close", channel }).success).toBe(
      false,
    );
  });

  it("test_reject_invalid_live_fields", () => {
    expect(socketMessageSchema.safeParse({ ...opened, editable: undefined }).success).toBe(false);
    const ack = { type: "live", event: "ack", channel: 3, state_vector: "AA" };
    expect(socketMessageSchema.safeParse(ack).success).toBe(false);
    expect(socketMessageSchema.safeParse({ ...opened, event: "unknown" }).success).toBe(false);
  });

  it("test_match_live_tag_arrays", () => {
    expect(liveMessageSchema.options.map((option) => option.shape.event.value)).toEqual(
      LIVE_EVENTS,
    );
    expect(liveCommandSchema.options.map((option) => option.shape.command.value)).toEqual(
      LIVE_COMMANDS,
    );
  });
});

describe("live binary frames", () => {
  it.each([FrameKind.Sync, FrameKind.DocAwareness, FrameKind.Pointer, FrameKind.View])(
    "test_round_trip_kind_%s",
    (kind) => {
      const payload = Uint8Array.of(0xab, 0xcd);
      const frame = encodeFrame(kind, 0x1234, payload);
      expect([...frame]).toEqual([kind, 0x34, 0x12, 0xab, 0xcd]);
      expect(decodeFrame(frame)).toEqual({ kind, channel: 0x1234, payload });
    },
  );

  it("test_decode_offset_frame_and_empty_payload", () => {
    const frame = Uint8Array.of(0xff, FrameKind.Sync, 0xff, 0xff);
    const expected = { kind: FrameKind.Sync, channel: 65535, payload: new Uint8Array() };
    expect(decodeFrame(frame.subarray(1))).toEqual(expected);
    expect(decodeFrame(frame.buffer.slice(1))).toEqual(expected);
  });

  it("test_reject_short_and_unknown_frames", () => {
    expect(decodeFrame(Uint8Array.of(FrameKind.Sync, 0))).toBeNull();
    expect(decodeFrame(Uint8Array.of(4, 0, 0))).toBeNull();
  });
});
