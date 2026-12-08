import { describe, expect, it } from "vitest";

import css from "./plan-overview.css?raw";

/// The unindented `.po-kpis` rule: the one that applies before any container query.
const base = /^\.po-kpis \{[^}]*\}/m.exec(css)?.[0] ?? "";
const folds = [...css.matchAll(/^@container plan-overview [^{]*\{.*?^\}/gms)].map((m) => m[0]);

describe("plan overview totals grid", () => {
  it("has one column for each of the six totals", () => {
    expect(base).toContain("grid-template-columns: repeat(6, minmax(0, 1fr))");
  });

  it("folds six tiles evenly, with no rule for a short or lone last row", () => {
    expect(folds).toHaveLength(2);
    expect(folds[0]).toMatch(/^@container plan-overview \(max-width: 860px\)/);
    for (const fold of folds) {
      expect(fold).not.toContain("nth-child(n + 4)");
      expect(fold).not.toContain("last-child");
    }
    expect(folds[0]).toContain("grid-column: span 2");
    expect(folds[1]).toContain("repeat(2, minmax(0, 1fr))");
  });
});
