import { expect, it } from "vitest";

import { composerBlock } from "./composer-gate";

const open = { stopping: false, readOnly: false };

it("blocks with the Codex reason while Codex reviews alone", () => {
  expect(composerBlock(null, { ...open, reviewerAlone: "codex" })).toBe(
    "Codex is reviewing; send when the next Claude step starts",
  );
});

it("blocks with the agy reason while agy reviews alone", () => {
  expect(composerBlock(null, { ...open, reviewerAlone: "agy" })).toBe(
    "Agy is reviewing; send when the next Claude step starts",
  );
});

it("does not block when no reviewer runs alone", () => {
  expect(composerBlock(null, open)).toBeNull();
  expect(composerBlock(null, { ...open, reviewerAlone: null })).toBeNull();
});

it("keeps stopping and read-only ahead of or beside a reviewer reason", () => {
  expect(composerBlock(null, { stopping: true, readOnly: false, reviewerAlone: "agy" })).toBe(
    "loom plan is stopping",
  );
  expect(composerBlock(null, { stopping: false, readOnly: true })).toBe("Read-only");
});
