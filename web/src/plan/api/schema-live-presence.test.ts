import { describe, expect, it } from "vitest";
import presence from "./fixtures/live-presence.json";
import {
  colourSchema,
  livePresenceMessageSchema,
  presenceCommandSchema,
} from "./schema-live-presence";

describe("live presence wire schemas", () => {
  it("test_parse_presence_command_fixtures", () => {
    for (const command of presence.commands) {
      const frame = command;
      expect(presenceCommandSchema.parse(frame)).toEqual(frame);
      expect(presenceCommandSchema.safeParse({ ...frame, extra: true }).success).toBe(false);
    }
  });

  it("test_parse_presence_message_fixtures", () => {
    for (const message of presence.messages) {
      const frame = message;
      expect(livePresenceMessageSchema.parse(frame)).toEqual(frame);
      expect(livePresenceMessageSchema.safeParse({ ...frame, extra: true }).success).toBe(false);
    }
  });

  it("test_reject_presence_entry_missing_required_fields", () => {
    const frame = presence.messages[0]!;
    const entry = (frame as { entries: Record<string, unknown>[] }).entries[0]!;
    for (const field of ["name", "role", "slot", "sharing", "claude"]) {
      const { [field]: _removed, ...rest } = entry;
      const entries = [rest];
      expect(livePresenceMessageSchema.safeParse({ ...frame, entries }).success).toBe(false);
    }
  });

  it("test_parse_a_stepped_colour_and_reject_steps_out_of_range", () => {
    for (const colour of [{ hue: 207 }, { hue: 128, l: 2, c: 0 }, { hue: 0, l: 0, c: 1 }]) {
      expect(colourSchema.parse(colour)).toEqual(colour);
    }
    for (const colour of [
      { hue: 207, l: 3 },
      { hue: 207, l: -1 },
      { hue: 207, c: 2 },
      { hue: 207, l: 0.5 },
      { hue: 360 },
      { hue: 207, extra: 1 },
    ]) {
      expect(colourSchema.safeParse(colour).success).toBe(false);
    }
    const frame = presence.messages[0]!;
    const entry = (frame as { entries: Record<string, unknown>[] }).entries[0]!;
    const entries = [{ ...entry, colour: { hue: 207, l: 3 } }];
    expect(livePresenceMessageSchema.safeParse({ ...frame, entries }).success).toBe(false);
  });

  it("test_parse_here_with_summary_location", () => {
    const frame = {
      type: "live_presence",
      command: "here",
      feature: "alpha",
      location: {
        kind: "document",
        path: "product/alpha/section_04.md",
        editing: false,
        summary: true,
      },
      hidden: false,
      input: true,
    };
    expect(presenceCommandSchema.parse(frame)).toEqual(frame);
    expect(
      presenceCommandSchema.safeParse({
        ...frame,
        location: { ...frame.location, extra: true },
      }).success,
    ).toBe(false);
  });

  it("test_parse_follow_message_when_follow_ends", () => {
    const frame = { type: "live_presence", event: "follow", feature: "alpha", target: null };
    expect(livePresenceMessageSchema.parse(frame)).toEqual(frame);
    expect(livePresenceMessageSchema.safeParse({ ...frame, target: undefined }).success).toBe(
      false,
    );
  });

  it("test_parse_follow_moved_message_and_chat_beside_a_document", () => {
    const moved = presence.messages.find((message) => message.event === "follow_moved")!;
    expect(livePresenceMessageSchema.safeParse({ ...moved, to_feature: undefined }).success).toBe(
      false,
    );
    expect(livePresenceMessageSchema.safeParse({ ...moved, target: null }).success).toBe(false);
    const here = presence.commands.find(
      (command) => command.command === "here" && "chat" in (command.location ?? {}),
    )!;
    const location = { ...(here as { location: object }).location };
    const bad = { ...here, location: { ...location, chat: { id: "chat-6" } } };
    expect(presenceCommandSchema.safeParse(bad).success).toBe(false);
  });

  it("test_validate_anchor_ids_as_unsigned_16_bit_integers", () => {
    const key = "doc:product/alpha/index.md";
    for (const id of [-1, 0.5, 0x10000]) {
      const command = { type: "live_presence", command: "anchor", id, key };
      const message = {
        type: "live_presence",
        event: "anchors",
        feature: "alpha",
        anchors: [[id, key]],
      };
      expect(presenceCommandSchema.safeParse(command).success).toBe(false);
      expect(livePresenceMessageSchema.safeParse(message).success).toBe(false);
    }
  });
});
