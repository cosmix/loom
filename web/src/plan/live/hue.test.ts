import { describe, expect, it } from "vitest";
import darkTokens from "@/aurora-ui/shared/styles/tokens-dark.css?raw";
import lightTokens from "@/aurora-ui/shared/styles/tokens-light.css?raw";
import fixture from "@/plan/api/fixtures/live-presence.json";
import { livePresenceMessageSchema } from "@/plan/api/schema-live-presence";
import { CLAUDE_HUE, fnv1a32, hueColour, hueInk, hueOfId, hueOfName } from "./hue";

/** The relative luminance of an opaque OKLCH colour, clipping linear sRGB to the display gamut. */
function luminance(lightness: number, chroma: number, hue: number): number {
  const radians = (hue * Math.PI) / 180;
  const a = chroma * Math.cos(radians);
  const b = chroma * Math.sin(radians);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const clamp = (channel: number) => Math.max(0, Math.min(1, channel));
  const red = clamp(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s);
  const green = clamp(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s);
  const blue = clamp(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function oklch(colour: string): [number, number, number] {
  const match = colour.match(/^oklch\(\s*([\d.]+)\s+([\d.]+)\s+(-?[\d.]+)(?:deg)?\s*\)$/);
  if (!match) throw new Error(`Expected an opaque OKLCH colour, got ${colour}`);
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

const contrast = (a: number, b: number) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);

/** Each theme family's own colour tokens and the surfaces a person's colour is drawn on. */
const families = [
  { name: "light", tokens: lightTokens, rule: /:root,\s*\.theme-preview\s*\{([^}]*)\}/ },
  { name: "dark", tokens: darkTokens, rule: /\n\.dark\s*\{([^}]*)\}/ },
] as const;

function token(body: string, name: string): number {
  const match = body.match(new RegExp(`--${name}:\\s*([\\d.]+);`));
  if (!match) throw new Error(`--${name} is not declared`);
  return Number(match[1]);
}

const hues = Array.from({ length: 72 }, (_, step) => step * 5);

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

  it("test_colour_and_ink_take_the_hue_and_leave_the_rest_to_the_theme", () => {
    expect(hueColour(207)).toBe("oklch(var(--live-l) var(--live-c) 207)");
    expect(hueInk(207)).toBe("oklch(var(--live-ink-l) var(--live-ink-c) 207)");
  });

  it("test_claude_hue_matches_the_one_the_server_sends", () => {
    const claude = fixture.messages
      .map((message) => livePresenceMessageSchema.parse(message))
      .flatMap((message) => (message.event === "presence_list" ? message.entries : []))
      .find((entry) => entry.claude);
    expect(claude?.colour.hue).toBe(CLAUDE_HUE);
  });

  it.each(families)(
    "test_set_the_colour_tokens_once_for_every_variant_of_the_$name family",
    ({ tokens, rule }) => {
      const body = tokens.match(rule)?.[1];
      expect(body).toBeDefined();
      const [l, c] = [token(body!, "live-l"), token(body!, "live-c")];
      expect(l).toBeGreaterThan(0.5);
      expect(l).toBeLessThan(0.8);
      expect(c).toBeGreaterThanOrEqual(0.12);
      // A variant that overrode them would escape the contrast checks below, which read the base.
      expect(tokens.match(/--live-l:/g)).toHaveLength(1);
    },
  );

  it.each(families)(
    "test_keep_colour_visible_on_every_surface_and_ink_readable_in_the_$name family",
    ({ tokens, rule }) => {
      const body = tokens.match(rule)![1];
      const [l, c] = [token(body, "live-l"), token(body, "live-c")];
      const [inkL, inkC] = [token(body, "live-ink-l"), token(body, "live-ink-c")];
      const surfaces = Array.from(
        tokens.matchAll(/--(?:background|card|popover):\s*(oklch\([^)]*\));/g),
        ([, colour]) => colour,
      );
      expect(surfaces.length).toBeGreaterThanOrEqual(9);
      for (const hue of hues) {
        const chip = luminance(l, c, hue);
        expect(
          contrast(chip, luminance(inkL, inkC, hue)),
          `ink on hue ${hue}`,
        ).toBeGreaterThanOrEqual(4.5);
        for (const surface of surfaces) {
          const [sl, sc, sh] = oklch(surface);
          expect(
            contrast(chip, luminance(sl, sc, sh)),
            `hue ${hue} on ${surface}`,
          ).toBeGreaterThanOrEqual(3);
        }
      }
    },
  );
});
