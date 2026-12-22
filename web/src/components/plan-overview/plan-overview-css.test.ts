import { describe, expect, it } from "vitest";

import css from "./plan-overview.css?raw";

/// The unindented `.po-kpis` rule: the one that applies before any container query.
const base = /^\.po-kpis \{[^}]*\}/m.exec(css)?.[0] ?? "";
const folds = [...css.matchAll(/^@container plan-overview [^{]*\{.*?^\}/gms)].map((m) => m[0]);

describe("plan overview totals grid", () => {
  it("places eight totals in two rows of four", () => {
    expect(base).toContain("grid-template-columns: repeat(4, minmax(0, 1fr))");
  });

  it("folds to two columns in narrow dialogs", () => {
    expect(folds).toHaveLength(1);
    expect(folds[0]).toContain("max-width: 640px");
    expect(folds[0]).toContain("repeat(2, minmax(0, 1fr))");
  });
});
