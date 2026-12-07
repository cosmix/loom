/**
 * A person's colour is a hue on the OKLCH wheel. The server picks it from their display name and
 * the hues others on the feature already hold (`loom/src/plan_server/live/presence/colours.rs`);
 * lightness and chroma come from the theme tokens `--live-l` and `--live-c`, ink from
 * `--live-ink-l` and `--live-ink-c`, so every theme gets a mid-lightness, clearly saturated
 * colour that its own ink reads on.
 */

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

/** The hue a display name hashes to, as the server starts from: case and padding do not matter. */
export function hueOfName(name: string): number {
  return fnv1a32(name.trim().toLowerCase()) % 360;
}

export function hueColour(hue: number): string {
  return `oklch(var(--live-l) var(--live-c) ${hue})`;
}

/** The pale fill of a selection in `hueColour(hue)`, as the server stamps it on a caret. */
export function hueTint(hue: number): string {
  return `color-mix(in oklch, ${hueColour(hue)} 25%, transparent)`;
}

/** The text colour for a chip filled with `hueColour(hue)`. */
export function hueInk(hue: number): string {
  return `oklch(var(--live-ink-l) var(--live-ink-c) ${hue})`;
}

export const CLAUDE_COLOUR = hueColour(CLAUDE_HUE);
