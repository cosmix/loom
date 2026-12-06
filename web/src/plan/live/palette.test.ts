import { describe, expect, it } from "vitest";
import darkTokens from "@/aurora-ui/shared/styles/tokens-dark.css?raw";
import lightTokens from "@/aurora-ui/shared/styles/tokens-light.css?raw";
import { colourOf, fnv1a32, hashIndex, PALETTE } from "./palette";
import presenceCss from "./presence.css?raw";

function luminance(colour: string): number {
  const match = colour.match(/^oklch\(\s*([\d.]+)\s+([\d.]+)\s+(-?[\d.]+)(?:deg)?\s*\)$/);
  if (!match) throw new Error(`Expected an opaque OKLCH colour, got ${colour}`);
  const lightness = Number(match[1]);
  const chroma = Number(match[2]);
  const radians = (Number(match[3]) * Math.PI) / 180;
  const a = chroma * Math.cos(radians);
  const b = chroma * Math.sin(radians);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  // Match the theme contracts by clipping linear sRGB channels to the display gamut.
  const clamp = (channel: number) => Math.max(0, Math.min(1, channel));
  const red = clamp(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s);
  const green = clamp(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s);
  const blue = clamp(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

const themes = [
  { theme: "light", tokens: lightTokens, rule: /:root\s*\{([^}]*)\}/ },
  { theme: "dark", tokens: darkTokens, rule: /\.dark\s*\{([^}]*)\}/ },
] as const;

describe("live presence palette", () => {
  it("test_palette_has_24_entries_in_index_order", () => {
    expect(PALETTE.map(({ index }) => index)).toEqual(Array.from({ length: 24 }, (_, i) => i));
  });

  it("test_hash_person_ids_as_utf8_fnv1a32", () => {
    for (const [id, hash] of [
      ["", 0x811c9dc5],
      ["a", 0xe40c292c],
      ["p-Δ", 0x7ae8c584],
    ] as const) {
      expect(fnv1a32(id)).toBe(hash);
      expect(hashIndex(id)).toBe(1 + (hash % 23));
    }
  });

  it("test_wrap_out_of_range_indices_through_person_colours", () => {
    for (const { theme } of themes) {
      expect(colourOf(0, theme)).toBe(PALETTE[0][theme]);
      expect(colourOf(23, theme)).toBe(PALETTE[23][theme]);
      expect(colourOf(24, theme)).toBe(PALETTE[1][theme]);
      expect(colourOf(47, theme)).toBe(PALETTE[1][theme]);
      expect(colourOf(-1, theme)).toBe(PALETTE[22][theme]);
    }
  });

  it.each(themes)("test_palette_contrast_on_$theme_backgrounds", ({ theme, tokens }) => {
    const backgrounds = Array.from(tokens.matchAll(/--background:\s*([^;]+);/g), ([, colour]) =>
      colour.trim(),
    );
    expect(backgrounds.length).toBeGreaterThan(0);
    for (const background of backgrounds) {
      const base = luminance(background);
      for (const entry of PALETTE) {
        const colour = luminance(entry[theme]);
        const ratio = (Math.max(base, colour) + 0.05) / (Math.min(base, colour) + 0.05);
        expect(ratio, `colour ${entry.index} on ${background}`).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it.each(themes)("test_css_matches_the_$theme_palette_and_its_ink", ({ theme, rule }) => {
    const body = presenceCss.match(rule)?.[1];
    expect(body).toBeDefined();
    const declare = (prefix: string) =>
      Object.fromEntries(
        Array.from(
          (body ?? "").matchAll(new RegExp(`(--live-colour-${prefix}\\d+):\\s*([^;]+);`, "g")),
          ([, name, value]) => [name, value.trim()],
        ),
      );
    const inkKey = theme === "light" ? "lightInk" : "darkInk";
    expect(declare("")).toEqual(
      Object.fromEntries(PALETTE.map((entry) => [`--live-colour-${entry.index}`, entry[theme]])),
    );
    expect(declare("ink-")).toEqual(
      Object.fromEntries(
        PALETTE.map((entry) => [`--live-colour-ink-${entry.index}`, entry[inkKey]]),
      ),
    );
  });

  it.each(themes)("test_ink_reads_on_every_chip_in_the_$theme_family", ({ theme }) => {
    const inkKey = theme === "light" ? "lightInk" : "darkInk";
    for (const entry of PALETTE) {
      const chip = luminance(entry[theme]);
      const ink = luminance(entry[inkKey]);
      const ratio = (Math.max(chip, ink) + 0.05) / (Math.min(chip, ink) + 0.05);
      expect(ratio, `ink ${entry.index} on its ${theme} chip`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("test_person_colours_have_hues_all_around_the_circle_and_read_as_colour", () => {
    const hues = PALETTE.slice(1)
      .map(({ light }) => Number(light.match(/oklch\([\d.]+ [\d.]+ ([\d.]+)\)/)![1]))
      .sort((a, b) => a - b);
    const gaps = hues.map((hue, i) => (i === 0 ? hue + 360 - hues.at(-1)! : hue - hues[i - 1]));
    expect(Math.max(...gaps)).toBeLessThanOrEqual(40);
    for (const entry of PALETTE) {
      for (const theme of ["light", "dark"] as const) {
        const chroma = Number(entry[theme].match(/oklch\([\d.]+ ([\d.]+) /)![1]);
        expect(chroma, `colour ${entry.index} in ${theme}`).toBeGreaterThanOrEqual(0.09);
      }
    }
  });
});
