import { describe, expect, it } from "vitest";

// `returnPlan(base, mine, theirs)` previews the server's three-way merge of a tab's offline
// text: `mine` is the tab's text, `theirs` the live document's text now.
import { returnPlan } from "./offline-return";

describe("offline return", () => {
  it("keeps both sides of a passage changed while offline", () => {
    const overlapping = returnPlan("a b c", "a B c", "a 2 c");
    expect(overlapping.text).toContain("B");
    expect(overlapping.text).toContain("2");
    expect(overlapping.overlaps).toHaveLength(1);

    const apart = returnPlan("a b c", "A b c", "a b C");
    expect(apart.text).toBe("A b C");
    expect(apart.overlaps).toHaveLength(0);
  });
});
