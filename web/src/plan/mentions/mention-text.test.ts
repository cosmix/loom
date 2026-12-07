import { expect, it } from "vitest";

import { insertMention, mentionQueryAt, pickedMentionIds } from "./mention-text";

const at = (text: string, caret = text.length) => mentionQueryAt(text, caret);

it("opens on a bare @ at the start and after whitespace", () => {
  expect(at("@")).toEqual({ start: 0, end: 1, prefix: "" });
  expect(at("Hello @")).toEqual({ start: 6, end: 7, prefix: "" });
  expect(at("line\n@Bo")).toEqual({ start: 5, end: 8, prefix: "Bo" });
});

it("does not open inside a word, for an email address, or for a lone @ and a space", () => {
  expect(at("me@example")).toBeNull();
  expect(at("a@@")).toBeNull();
  expect(at("@ ")).toBeNull();
  expect(at("no at sign")).toBeNull();
});

it("keeps a query with a space inside it, and closes it once the name is finished", () => {
  expect(at("@Jane D")?.prefix).toBe("Jane D");
  expect(at("@Jane Doe ")).toBeNull();
});

it("reaches to the end of the word the caret is in, and not with a selection", () => {
  expect(mentionQueryAt("@Bo and more", 3)).toEqual({ start: 0, end: 3, prefix: "Bo" });
  expect(mentionQueryAt("@Bonus", 3)).toEqual({ start: 0, end: 6, prefix: "Bo" });
  expect(mentionQueryAt("@Bonus", 1, 4)).toBeNull();
});

it("replaces the partial with @Name and a space, and puts the caret after that space", () => {
  const query = { start: 6, end: 9, prefix: "Bo" };
  expect(insertMention("Hello @Bo", query, "Bo Reyes")).toEqual({
    value: "Hello @Bo Reyes ",
    caret: 16,
  });
  // The space that was already there is the mention's own.
  expect(insertMention("Hello @Bo there", { ...query, end: 9 }, "Bo Reyes")).toEqual({
    value: "Hello @Bo Reyes there",
    caret: 16,
  });
});

it("counts a person as mentioned only while their whole name stands after an @", () => {
  const people = [
    { id: "a", display_name: "Ada" },
    { id: "b", display_name: "Bo Reyes" },
  ];
  expect(pickedMentionIds("hi @Ada and @Bo Reyes", people)).toEqual(["a", "b"]);
  expect(pickedMentionIds("hi @Adam and @Bo", people)).toEqual([]);
  expect(pickedMentionIds("mail Ada@example", people)).toEqual([]);
});
