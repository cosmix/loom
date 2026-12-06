import { afterEach, beforeEach, expect, it } from "vitest";

import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { serverInfoAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";
import { checklist } from "./context-kit";
import { viewedOfPath } from "./viewed-document";

beforeEach(() => {
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, docs_root: "docs" }));
});

afterEach(() => {
  store.set(serverInfoAtom, null);
});

it.each([
  ["/f/atlas/vision", "docs/product/atlas/index.md"],
  ["/f/atlas/product/section_05", "docs/product/atlas/section_05.md"],
  ["/f/atlas/source/plans/atlas/index.md", "docs/plans/atlas/index.md"],
  ["/files/product/atlas/notes.md", "docs/product/atlas/notes.md"],
] as const)("%s attaches %s under a docs root", (pathname, path) => {
  expect(viewedOfPath(pathname, checklist()).path).toBe(path);
});
