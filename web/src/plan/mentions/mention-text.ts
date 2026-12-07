import type { PersonView } from "@/plan/api/schema";

/** The `@partial` the caret is in: where it starts and ends in the text, and the words after the `@`. */
export type MentionQuery = { start: number; end: number; prefix: string };

/**
 * An `@` at the start or after a character that is not a letter, digit, `_` or `@` (so an email
 * address never opens the list), then up to 40 characters on the same line. The first may not be
 * a space: `@ ` is not a mention.
 */
const OPEN = /(?:^|[^\p{L}\p{N}_@])@((?:[^\s@][^\n@]{0,39})?)$/u;

/**
 * The mention being typed with the caret at `caret`, or null. A query that ends in a space is a
 * finished name (`@Jane Doe `), so inserting a name never reopens the list.
 */
export function mentionQueryAt(
  text: string,
  caret: number,
  selectionEnd = caret,
): MentionQuery | null {
  if (caret !== selectionEnd) return null;
  const match = OPEN.exec(text.slice(0, caret));
  if (!match || /\s$/u.test(match[1])) return null;
  const prefix = match[1];
  const rest = /^[^\s@]*/u.exec(text.slice(caret))?.[0] ?? "";
  return { start: caret - prefix.length - 1, end: caret + rest.length, prefix };
}

/** The text with `@partial` replaced by `@name `, and where the caret goes: after that space. */
export function insertMention(
  text: string,
  query: MentionQuery,
  name: string,
): { value: string; caret: number } {
  const mention = `@${name} `;
  // A space already there is the one the mention ends with.
  const tail = text.slice(query.end).replace(/^ /u, "");
  return {
    value: text.slice(0, query.start) + mention + tail,
    caret: query.start + mention.length,
  };
}

function stillMentioned(text: string, name: string): boolean {
  const word = /[\p{L}\p{N}_]/u;
  return text.split("@").some((tail, index, parts) => {
    if (index === 0 || !tail.startsWith(name)) return false;
    return (
      !word.test(Array.from(parts[index - 1]).at(-1) ?? "") &&
      !word.test(Array.from(tail.slice(name.length))[0] ?? "")
    );
  });
}

/** The people whose `@name` is still in the text: a name edited away is no longer mentioned. */
export function pickedMentionIds(text: string, people: PersonView[]): string[] {
  return people.filter((person) => stillMentioned(text, person.display_name)).map(({ id }) => id);
}
