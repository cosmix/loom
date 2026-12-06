import { afterEach, beforeEach, describe, expect, it } from "vitest";

import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { docRel, repoRel, resolveLink } from "@/plan/files/address";
import { serverInfoAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";

beforeEach(() => {
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, docs_root: "docs" }));
});

afterEach(() => {
  store.set(serverInfoAtom, null);
});

describe("planner address helpers under a docs root", () => {
  it("prefixes and strips the docs root the server sent", () => {
    expect(repoRel("plans/x.md")).toBe("docs/plans/x.md");
    expect(docRel("docs/plans/x.md")).toBe("plans/x.md");
  });

  it("keeps links inside the docs root as docs and the rest as outside", () => {
    expect(resolveLink("docs/plans/x.md", "../product/a.md")).toEqual({
      kind: "doc",
      path: "docs/product/a.md",
      anchor: null,
    });
    expect(resolveLink("docs/plans/x.md", "../../src/main.rs")).toEqual({
      kind: "outside",
      target: "/src/main.rs",
    });
  });
});
