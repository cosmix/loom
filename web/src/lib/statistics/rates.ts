import { atomWithStorage } from "jotai/utils";

import type { TokenUsage } from "@/api/schema";

/// Dollars per million tokens.
export interface Rate {
  input: number;
  cache_write: number;
  cache_read: number;
  output: number;
}

/// Keyed by model id. The operator types every price; none ships with the page.
export type RateCard = Readonly<Record<string, Rate>>;

export const rateCardAtom = atomWithStorage<RateCard>("loom:stats-rates", {}, undefined, {
  getOnInit: true,
});

const KINDS = ["input", "cache_write", "cache_read", "output"] as const;
const PER = 1_000_000;
/// Dollars per million tokens. A bound far above any price, so a product with a token
/// count stays finite and a share of a total is never `NaN`.
const MAX_RATE = 1e9;

function isRate(value: number): boolean {
  return Number.isFinite(value) && value >= 0 && value <= MAX_RATE;
}

/// The model's rate when all four prices are usable. The card comes from browser
/// storage, so its shape is not trusted.
function rateOf(model: string, rates: RateCard): Rate | null {
  if (typeof rates !== "object" || rates === null || !Object.hasOwn(rates, model)) return null;
  const rate = rates[model];
  if (typeof rate !== "object" || rate === null) return null;
  const usable = KINDS.every((kind) => isRate(rate[kind]));
  return usable ? rate : null;
}

/// Dollars for `tokens` of `model`; null when the model has no rate.
export function usageCost(model: string, tokens: TokenUsage, rates: RateCard): number | null {
  const rate = rateOf(model, rates);
  if (rate === null) return null;
  return KINDS.reduce((sum, kind) => sum + tokens[kind] * rate[kind], 0) / PER;
}

/// A rate card input: empty, non-numeric, negative and over-bound text is no rate.
export function parseRate(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const value = Number(trimmed);
  return isRate(value) ? value : null;
}
