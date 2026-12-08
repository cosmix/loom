import { createStore } from "jotai/vanilla";
import { describe, expect, it } from "vitest";

import { addAttachmentAtom, pendingAttachmentsAtom } from "./atoms";
import type { AttachmentDraft, FindingsDraft } from "./types";

const findings: FindingsDraft = {
  kind: "findings",
  feature: "atlas",
  ids: ["F-1", "F-2"],
  group: "G-1",
  label: "G-1 · 2 findings",
};

const source: AttachmentDraft = {
  kind: "source",
  path: "doc/product/section_06.md",
  anchor: "heading",
  text: "selected text",
  lines: { start: 2, end: 3 },
  stageId: null,
  hash: "sha256:one",
};

const summary: AttachmentDraft = {
  kind: "summary",
  summary: "product/section_05",
  sentence: "s-3fa9c2d1",
  text: "A sentence.",
  restsOn: [{ path: "doc/product/section_05.md", anchor: "heading" }],
  hash: null,
};

describe("attachment atoms", () => {
  it("deduplicates source drafts by value and retains distinct metadata", () => {
    const store = createStore();
    expect(store.get(pendingAttachmentsAtom)).toEqual([]);
    store.set(addAttachmentAtom, source);
    store.set(addAttachmentAtom, { ...source, lines: { end: 3, start: 2 } });
    expect(store.get(pendingAttachmentsAtom)).toEqual([source]);

    const changed = { ...source, hash: "sha256:two" };
    store.set(addAttachmentAtom, changed);
    store.set(addAttachmentAtom, { ...source, lines: null });
    expect(store.get(pendingAttachmentsAtom)).toEqual([
      source,
      changed,
      { ...source, lines: null },
    ]);
  });

  it("deduplicates summary references by value and preserves different references", () => {
    const store = createStore();
    store.set(addAttachmentAtom, summary);
    store.set(addAttachmentAtom, {
      ...summary,
      restsOn: [{ anchor: "heading", path: "doc/product/section_05.md" }],
    });
    const changed = {
      ...summary,
      restsOn: [{ path: "doc/product/section_05.md", anchor: "other" }],
    };
    store.set(addAttachmentAtom, changed);
    store.set(addAttachmentAtom, source);
    expect(store.get(pendingAttachmentsAtom)).toEqual([summary, changed, source]);
  });

  it("holds a findings scope once whatever the order of its ids", () => {
    const store = createStore();
    store.set(addAttachmentAtom, findings);
    store.set(addAttachmentAtom, { ...findings, ids: ["F-2", "F-1"], label: "another label" });
    expect(store.get(pendingAttachmentsAtom)).toEqual([findings]);
  });

  it("keeps findings scopes that differ in ids, group or feature", () => {
    const store = createStore();
    const scopes: FindingsDraft[] = [
      findings,
      { ...findings, ids: ["F-1"] },
      { ...findings, ids: ["F-1", "F-3"] },
      { ...findings, group: null },
      { ...findings, feature: "other" },
    ];
    for (const scope of scopes) store.set(addAttachmentAtom, scope);
    store.set(addAttachmentAtom, source);
    expect(store.get(pendingAttachmentsAtom)).toEqual([...scopes, source]);
  });
});
