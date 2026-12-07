import { expect, it } from "vitest";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";

import {
  mentionEntries,
  withPresentPeople,
  type EntryContext,
  type MentionEntry,
} from "./mention-entries";

const ada = { id: "ada", display_name: "Ada Lovelace", email: "ada@example.test" };
const bo = { id: "bo", display_name: "Bo Reyes", email: "bo@example.test" };
const cy = { id: "cy", display_name: "Cy Reyes", email: null };
const dee = { id: "dee", display_name: "Dee Stewart-Reyes", email: null };

function names(overrides: Partial<EntryContext>): string[] {
  const entries = mentionEntries({
    prefix: "",
    people: [ada, bo, cy, dee],
    claude: false,
    here: new Set(),
    you: null,
    ...overrides,
  });
  return entries.map((entry: MentionEntry) =>
    entry.kind === "claude" ? "claude" : entry.person.display_name,
  );
}

it("lists everyone for a bare @, those here now first", () => {
  expect(names({})).toEqual(["Ada Lovelace", "Bo Reyes", "Cy Reyes", "Dee Stewart-Reyes"]);
  expect(names({ here: new Set(["cy", "dee"]) })).toEqual([
    "Cy Reyes",
    "Dee Stewart-Reyes",
    "Ada Lovelace",
    "Bo Reyes",
  ]);
});

it("filters without regard to case: name prefix, then any word's prefix, then anywhere", () => {
  expect(names({ prefix: "REY" })).toEqual(["Bo Reyes", "Cy Reyes", "Dee Stewart-Reyes"]);
  expect(names({ prefix: "ov" })).toEqual(["Ada Lovelace"]);
  expect(names({ prefix: "v" })).toEqual(["Ada Lovelace"]);
  expect(names({ prefix: "nobody" })).toEqual([]);
});

it("matches an email's start and a typed first and last name", () => {
  expect(names({ prefix: "ada@" })).toEqual(["Ada Lovelace"]);
  expect(names({ prefix: "bo r" })).toEqual(["Bo Reyes"]);
});

it("offers Claude first while what was typed starts it, only where the field may address it", () => {
  expect(names({ claude: true })[0]).toBe("claude");
  expect(names({ claude: true, prefix: "CL" })).toEqual(["claude"]);
  expect(names({ claude: true, prefix: "ad" })).toEqual(["Ada Lovelace"]);
  expect(names({ claude: false, prefix: "cl" })).toEqual([]);
});

it("keeps the reader in the list, after the others of the same fit", () => {
  expect(names({ you: "ada", here: new Set(["ada", "bo"]) })).toEqual([
    "Bo Reyes",
    "Cy Reyes",
    "Dee Stewart-Reyes",
    "Ada Lovelace",
  ]);
});

const seen = (person: string, name: string, claude = false) =>
  ({
    person,
    name,
    claude,
    avatar: person === "dot" ? "https://avatar.test/dot.png" : undefined,
  }) as LivePresenceEntry;

it("adds present people the lookup lacks, keeping the lookup's row and leaving Claude out", () => {
  const merged = withPresentPeople(
    [ada],
    [seen("ada", "Ada"), seen("dot", "Dot Fenn"), seen("", "Claude", true), seen("c", "x", true)],
  );
  expect(merged).toEqual([
    ada,
    { id: "dot", display_name: "Dot Fenn", avatar: "https://avatar.test/dot.png" },
  ]);
});

it("leaves out a present person whose presence carries no name, so no id is ever written", () => {
  expect(withPresentPeople([], [seen("nick:1", ""), seen("nick:2", "  ")])).toEqual([]);
  expect(withPresentPeople([bo], [seen("nick:1", ""), seen("dot", "Dot Fenn")])).toEqual([
    bo,
    { id: "dot", display_name: "Dot Fenn", avatar: "https://avatar.test/dot.png" },
  ]);
});
