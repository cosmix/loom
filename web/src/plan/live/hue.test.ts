import { describe, expect, it } from "vitest";
import fixture from "@/plan/api/fixtures/live-presence.json";
import { livePresenceMessageSchema } from "@/plan/api/schema-live-presence";
import {
  CLAUDE_HUE,
  DEFAULT_C,
  DEFAULT_L,
  fnv1a32,
  hueColour,
  hueInk,
  hueOfId,
  hueOfName,
  hueTint,
} from "./hue";

describe("person colour hues", () => {
  it("test_hash_ids_as_utf8_fnv1a32", () => {
    for (const [id, hash] of [
      ["", 0x811c9dc5],
      ["a", 0xe40c292c],
      ["p-Δ", 0x7ae8c584],
    ] as const) {
      expect(fnv1a32(id)).toBe(hash);
      expect(hueOfId(id)).toBe(hash % 360);
    }
  });

  it("test_name_hue_ignores_case_and_padding", () => {
    expect(hueOfName("  Bo Lee\t")).toBe(fnv1a32("bo lee") % 360);
    expect(hueOfName("BO LEE")).toBe(hueOfName("bo lee"));
  });

  it("test_colour_and_ink_take_the_default_steps_when_the_server_sends_none", () => {
    expect(DEFAULT_L).toBe(1);
    expect(DEFAULT_C).toBe(1);
    expect(hueColour({ hue: 207 })).toBe("oklch(var(--live-l-1) var(--live-c-1) 207)");
    expect(hueInk({ hue: 207 })).toBe("oklch(var(--live-ink-l) var(--live-ink-c) 207)");
    expect(hueTint({ hue: 207 })).toBe(
      "color-mix(in oklch, oklch(var(--live-l-1) var(--live-c-1) 207) 25%, transparent)",
    );
  });

  it("test_colour_and_ink_take_the_steps_the_server_sends", () => {
    const colour = { hue: 128, l: 2, c: 0 };
    expect(hueColour(colour)).toBe("oklch(var(--live-l-2) var(--live-c-0) 128)");
    // One ink for every step: only the hue varies.
    expect(hueInk(colour)).toBe("oklch(var(--live-ink-l) var(--live-ink-c) 128)");
    expect(hueInk({ hue: 128, l: 0, c: 1 })).toBe(hueInk(colour));
    expect(hueTint(colour)).toBe(`color-mix(in oklch, ${hueColour(colour)} 25%, transparent)`);
    // A step left out is the default one, not the first.
    expect(hueColour({ hue: 128, l: 0 })).toBe("oklch(var(--live-l-0) var(--live-c-1) 128)");
    expect(hueColour({ hue: 128, c: 0 })).toBe("oklch(var(--live-l-1) var(--live-c-0) 128)");
  });

  it("test_claude_hue_matches_the_one_the_server_sends", () => {
    const claude = fixture.messages
      .map((message) => livePresenceMessageSchema.parse(message))
      .flatMap((message) => (message.event === "presence_list" ? message.entries : []))
      .find((entry) => entry.claude);
    expect(claude?.colour.hue).toBe(CLAUDE_HUE);
  });
});
