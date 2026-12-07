import { describe, expect, it } from "vitest";
import darkTokens from "./tokens-dark.css?raw";
import lightTokens from "./tokens-light.css?raw";

/** A person's colour is `oklch(--live-l-<l> --live-c-<c> <hue>)` with the one ink `oklch(--live-ink-l --live-ink-c <hue>)`. */
const L_STEPS = [0, 1, 2] as const;
const C_STEPS = [0, 1] as const;
const HUES = Array.from({ length: 360 }, (_, hue) => hue);

type Oklch = readonly [lightness: number, chroma: number, hue: number];

/** The relative luminance of an opaque OKLCH colour, clipping linear sRGB to the display gamut. */
function luminance([lightness, chroma, hue]: Oklch): number {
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

function contrast(a: Oklch, b: Oklch): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

function parseOklch(colour: string): Oklch {
  const match = colour.match(/^oklch\(\s*([\d.]+)\s+([\d.]+)\s+(-?[\d.]+)(?:deg)?\s*\)$/);
  if (!match) throw new Error(`Expected an opaque OKLCH colour, got ${colour}`);
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

/** Each theme family's token file, the rule that holds its shared tokens, and its surfaces. */
const families = [
  { name: "light", tokens: lightTokens, rule: /:root,\s*\.theme-preview\s*\{([^}]*)\}/ },
  { name: "dark", tokens: darkTokens, rule: /\n\.dark\s*\{([^}]*)\}/ },
] as const;

function tokenValue(body: string, name: string): number {
  const match = body.match(new RegExp(`--${name}:\\s*([\\d.]+);`));
  if (!match) throw new Error(`--${name} is not declared`);
  return Number(match[1]);
}

function surfacesOf(tokens: string): string[] {
  return Array.from(
    tokens.matchAll(/--(?:background|card|popover|sidebar|muted):\s*(oklch\([^)]*\));/g),
    ([, colour]) => colour!,
  );
}

type Step = { l: number; c: number; fill: [number, number]; ink: [number, number] };

function stepsOf(body: string): Step[] {
  return L_STEPS.flatMap((l) =>
    C_STEPS.map((c) => ({
      l,
      c,
      fill: [tokenValue(body, `live-l-${l}`), tokenValue(body, `live-c-${c}`)] as [number, number],
      ink: [tokenValue(body, "live-ink-l"), tokenValue(body, "live-ink-c")] as [number, number],
    })),
  );
}

/** The lowest fill-on-surface and ink-on-fill contrast of one step over every hue and surface. */
function worst(step: Step, surfaces: string[]) {
  let fillOnSurface = { ratio: Infinity, at: "" };
  let inkOnFill = { ratio: Infinity, at: "" };
  for (const hue of HUES) {
    const fill: Oklch = [...step.fill, hue];
    const ink: Oklch = [...step.ink, hue];
    const inkRatio = contrast(ink, fill);
    if (inkRatio < inkOnFill.ratio) inkOnFill = { ratio: inkRatio, at: `hue ${hue}` };
    for (const surface of surfaces) {
      const ratio = contrast(fill, parseOklch(surface));
      if (ratio < fillOnSurface.ratio) fillOnSurface = { ratio, at: `hue ${hue} on ${surface}` };
    }
  }
  return { fillOnSurface, inkOnFill };
}

describe("person colour steps", () => {
  it.each(families)(
    "test_declare_every_step_once_in_the_$name family",
    ({ tokens, rule }) => {
      const body = tokens.match(rule)?.[1];
      expect(body).toBeDefined();
      expect(stepsOf(body!)).toHaveLength(L_STEPS.length * C_STEPS.length);
      // A variant that overrode a step would escape the contrast checks, which read the base.
      const declared = [
        ...L_STEPS.map((l) => `live-l-${l}`),
        ...C_STEPS.map((c) => `live-c-${c}`),
        "live-ink-l",
        "live-ink-c",
      ];
      for (const token of declared) {
        expect(tokens.match(new RegExp(`--${token}:`, "g")), `--${token}`).toHaveLength(1);
      }
    },
  );

  it.each(families)(
    "test_order_the_lightness_steps_and_the_chroma_steps_in_the_$name family",
    ({ tokens, rule }) => {
      const body = tokens.match(rule)![1]!;
      const lightness = L_STEPS.map((l) => tokenValue(body, `live-l-${l}`));
      const chroma = C_STEPS.map((c) => tokenValue(body, `live-c-${c}`));
      expect(lightness).toEqual([...lightness].sort((a, b) => a - b));
      expect(new Set(lightness).size).toBe(L_STEPS.length);
      expect(chroma[0]).toBeLessThan(chroma[1]!);
    },
  );

  it.each(families)(
    "test_keep_every_fill_visible_on_every_surface_and_ink_readable_in_the_$name family",
    ({ name, tokens, rule }) => {
      const surfaces = surfacesOf(tokens);
      expect(surfaces.length).toBeGreaterThanOrEqual(20);
      for (const step of stepsOf(tokens.match(rule)![1]!)) {
        const { fillOnSurface, inkOnFill } = worst(step, surfaces);
        const label = `${name} theme, l ${step.l}, c ${step.c}`;
        expect(fillOnSurface.ratio, `${label}: fill on surface, ${fillOnSurface.at}`).toBeGreaterThanOrEqual(3);
        expect(inkOnFill.ratio, `${label}: ink on fill, ${inkOnFill.at}`).toBeGreaterThanOrEqual(4.5);
      }
    },
  );
});
