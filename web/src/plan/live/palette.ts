import palette from "./palette.json";

interface PaletteEntry {
  readonly index: number;
  readonly light: string;
  readonly dark: string;
  /** The text colour for a chip filled with `light`, and with `dark`. */
  readonly lightInk: string;
  readonly darkInk: string;
  readonly hsb: readonly number[];
}

export const PALETTE: readonly PaletteEntry[] = palette;
const PERSON_COLOUR_COUNT = 23;
const encoder = new TextEncoder();

export function colourOf(index: number, theme: "light" | "dark"): string {
  if (index >= 0 && index <= PERSON_COLOUR_COUNT) return PALETTE[index][theme];
  // Wrap through the person colours without reusing Claude's reserved index 0.
  const offset = (index - 1) % PERSON_COLOUR_COUNT;
  const wrapped = 1 + ((offset + PERSON_COLOUR_COUNT) % PERSON_COLOUR_COUNT);
  return PALETTE[wrapped][theme];
}

export function fnv1a32(value: string): number {
  let hash = 0x811c9dc5;
  for (const byte of encoder.encode(value)) {
    hash = Math.imul(hash ^ byte, 0x01000193);
  }
  return hash >>> 0;
}

export function hashIndex(personId: string): number {
  return 1 + (fnv1a32(personId) % PERSON_COLOUR_COUNT);
}
