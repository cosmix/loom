import { expect, it } from "vitest";

import { modelShares } from "@/lib/tokens";

it("modelShares weights the share of each model by cost", () => {
  const shares = modelShares([
    { model: "a", effort: null, total: { input: 0, cache_write: 1000, cache_read: 0, output: 0 } },
    { model: "b", effort: null, total: { input: 0, cache_write: 0, cache_read: 0, output: 1000 } },
  ]);

  expect(shares.map((share) => share.model)).toEqual(["b", "a"]);
  expect(shares[0]?.share).toBeCloseTo(0.8, 10);
  expect(shares[1]?.share).toBeCloseTo(0.2, 10);
});
