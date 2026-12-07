import type { Colour } from "@/plan/api/schema-live-presence";

/**
 * A person's colour is a hue on the OKLCH wheel plus a lightness step (0 darkest, 2 lightest) and
 * a chroma step (0 lower, 1 higher). The server picks all three from their display name and the
 * colours others on the feature already hold, moving a colour that sits too near another apart
 * (`loom/src/plan_server/live/presence/colours.rs`). The values behind the steps come from the
 * theme tokens `--live-l-<l>` and `--live-c-<c>`, the ink from `--live-ink-l` and
 * `--live-ink-c`, so every theme gets a colour its own ink reads on. A step the server omits
 * is the default one.
 */

/** The lightness and chroma step of a colour that carries none. */
export const DEFAULT_L = 1;
export const DEFAULT_C = 1;

/** Claude's reserved hue; the server gives Claude the same one. */
export const CLAUDE_HUE = 41;

const encoder = new TextEncoder();

/** The 32-bit FNV-1a hash over UTF-8 bytes, as the server computes it. */
export function fnv1a32(value: string): number {
  let hash = 0x811c9dc5;
  for (const byte of encoder.encode(value)) {
    hash = Math.imul(hash ^ byte, 0x01000193);
  }
  return hash >>> 0;
}

/** The hue an id hashes to, for someone the server has not sent a colour for. */
export function hueOfId(id: string): number {
  return fnv1a32(id) % 360;
}

/**
 * A display name as colours see it: case and surrounding whitespace do not matter. The server
 * trims by Unicode White_Space (`name_key`), which is not what `String.trim` strips (it also
 * strips U+FEFF and leaves U+0085), so the trim here is the same property.
 */
export function nameKey(name: string): string {
  return name.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "").toLowerCase();
}

/** The hue a display name hashes to, as the server starts from: case and padding do not matter. */
export function hueOfName(name: string): number {
  return fnv1a32(nameKey(name)) % 360;
}

export function hueColour({ hue, l = DEFAULT_L, c = DEFAULT_C }: Colour): string {
  return `oklch(var(--live-l-${l}) var(--live-c-${c}) ${hue})`;
}

/** The pale fill of a selection in `hueColour(colour)`, as the server stamps it on a caret. */
export function hueTint(colour: Colour): string {
  return `color-mix(in oklch, ${hueColour(colour)} 25%, transparent)`;
}

/** The text colour for a chip filled with `hueColour(colour)`. */
export function hueInk({ hue }: Colour): string {
  return `oklch(var(--live-ink-l) var(--live-ink-c) ${hue})`;
}

export const CLAUDE_COLOUR = hueColour({ hue: CLAUDE_HUE });
