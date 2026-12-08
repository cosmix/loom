import { describe, expect, it } from "vitest";

import type { CommandsView } from "@/plan/api/schema-session-commands";

import { asDelivered } from "./composer-hooks";
import { messageProblem } from "./message-problem";

const commands: CommandsView = { state: "loading", generation: null, reason: null, entries: [] };

const chip = asDelivered({
  kind: "findings",
  feature: "atlas",
  ids: Array.from({ length: 200 }, (_, n) => `F-${n + 1}`),
  group: "G-1",
  label: "G-1 · 200 findings",
});

// The server fills a findings chip in with the ledger's path, the ids and a quote of the entries,
// none of which the browser holds.
describe("the size check of a message with a findings chip", () => {
  it("leaves room for what the server adds to each chip", () => {
    const text = "x".repeat(97_000);
    expect(messageProblem(text, [], commands)).toBeNull();
    expect(messageProblem(text, [chip], commands)).toMatch(/over the 100,000-byte limit\.$/);
  });

  // The quote is cut by characters, and a character takes up to 4 bytes.
  it("leaves room for a quote of non-ASCII entries", () => {
    const one = asDelivered({
      kind: "findings",
      feature: "atlas",
      ids: ["F-1"],
      group: null,
      label: "F-1",
    });
    expect(messageProblem("x".repeat(96_000), [one], commands)).toMatch(
      /over the 100,000-byte limit\.$/,
    );
  });

  it("passes a message that fits with the reserve", () => {
    expect(messageProblem("x".repeat(75_000), [chip, chip], commands)).toBeNull();
  });
});
