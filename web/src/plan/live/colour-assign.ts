import type { Colour } from "@/plan/api/schema-live-presence";

import { CLAUDE_HUE, DEFAULT_C, DEFAULT_L, hueOfName } from "./hue";

/**
 * The colour the server gives a person from their display name, ported from `assign` in
 * `loom/src/plan_server/live/presence/colours.rs`: the default-step colour the name hashes to when
 * it is far enough from everyone present and from Claude, else the grid colour farthest from its
 * nearest neighbour. `presence-colours.json` pins both implementations to the same answers.
 * Keep the constants and the order of the arithmetic in step with the Rust file: the distances
 * are rounded to millionths there and here, so a change on one side only shows up as a mismatch.
 */

const HUES = 360;
const L_STEPS = 3;
const C_STEPS = 2;
/** The default-step colours 30 degrees of hue apart, in OKLab millionths (`MIN_DISTANCE`). */
const MIN_DISTANCE = 69_881;
/** Nominal OKLab lightness spacing between steps (`L_SPACING`). */
const L_SPACING = 0.069;
const REF_L = [0, L_SPACING, 2 * L_SPACING];
/** Nominal OKLab chroma per chroma step (`REF_C`). */
const REF_C = [0.08, 0.135];
const HUE_DIFFS = 181;
const STEPS = L_STEPS * C_STEPS;
const STEP_PAIRS = STEPS * STEPS;
const CLAUDE: Required<Colour> = { hue: CLAUDE_HUE, l: DEFAULT_L, c: DEFAULT_C };

function hueDistance(a: number, b: number): number {
  const delta = Math.abs(a - b) % HUES;
  return Math.min(delta, HUES - delta);
}

function step({ l = DEFAULT_L, c = DEFAULT_C }: Colour): number {
  return l * C_STEPS + c;
}

/** Euclidean OKLab distance between two steps at a hue difference, in millionths. */
function oklabDistance(dh: number, first: number, second: number): number {
  const [l1, c1] = [Math.floor(first / C_STEPS), REF_C[first % C_STEPS]!];
  const [l2, c2] = [Math.floor(second / C_STEPS), REF_C[second % C_STEPS]!];
  const cos = Math.cos(dh * (Math.PI / 180));
  const dl = REF_L[l1]! - REF_L[l2]!;
  const squared = dl * dl + c1 * c1 + c2 * c2 - 2 * c1 * c2 * cos;
  return Math.round(Math.sqrt(Math.max(0, squared)) * 1e6);
}

let table: Uint32Array | undefined;

function distanceTable(): Uint32Array {
  if (table) return table;
  const built = new Uint32Array(HUE_DIFFS * STEP_PAIRS);
  for (let dh = 0; dh < HUE_DIFFS; dh += 1) {
    for (let first = 0; first < STEPS; first += 1) {
      for (let second = 0; second < STEPS; second += 1) {
        built[dh * STEP_PAIRS + first * STEPS + second] = oklabDistance(dh, first, second);
      }
    }
  }
  table = built;
  return built;
}

function distance(a: Colour, b: Colour): number {
  return distanceTable()[hueDistance(a.hue, b.hue) * STEP_PAIRS + step(a) * STEPS + step(b)]!;
}

/** The distance from `colour` to the nearest of `taken`; null once one is nearer than `floor`. */
function gapFrom(colour: Colour, taken: readonly Colour[], floor: number): number | null {
  let nearest = Number.POSITIVE_INFINITY;
  for (const other of taken) {
    nearest = Math.min(nearest, distance(colour, other));
    if (nearest < floor) return null;
  }
  return nearest;
}

function* grid(): Generator<Required<Colour>> {
  for (let hue = 0; hue < HUES; hue += 1) {
    for (let l = 0; l < L_STEPS; l += 1) {
      for (let c = 0; c < C_STEPS; c += 1) yield { hue, l, c };
    }
  }
}

type Ranked = { colour: Required<Colour>; gap: number; toHashed: number };

/** Whether `a` outranks `b`: the larger gap, then nearer the hashed colour, then the lower hue, l, c. */
function outranks(a: Ranked, b: Ranked): boolean {
  if (a.gap !== b.gap) return a.gap > b.gap;
  if (a.toHashed !== b.toHashed) return a.toHashed < b.toHashed;
  return (
    a.colour.hue < b.colour.hue ||
    (a.colour.hue === b.colour.hue &&
      (a.colour.l < b.colour.l || (a.colour.l === b.colour.l && a.colour.c < b.colour.c)))
  );
}

/**
 * The colour the server gives `name` among the people `present` on the feature (everyone but
 * Claude, who is always counted, and the person themselves).
 */
export function assignColour(present: readonly Colour[], name: string): Required<Colour> {
  const hashed = { hue: hueOfName(name), l: DEFAULT_L, c: DEFAULT_C };
  // Built once: the grid scan below asks for the gap of each of its colours.
  const taken = [...present, CLAUDE];
  const hashedGap = gapFrom(hashed, taken, 0) ?? Number.POSITIVE_INFINITY;
  if (hashedGap >= MIN_DISTANCE) return hashed;
  let best: Ranked | null = null;
  for (const colour of grid()) {
    const gap = gapFrom(colour, taken, best?.gap ?? 0);
    if (gap === null) continue;
    const ranked = { colour, gap, toHashed: distance(colour, hashed) };
    if (best === null || outranks(ranked, best)) best = ranked;
  }
  return best?.colour ?? hashed;
}
