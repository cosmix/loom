import type { ChatRow, MessageView } from "@/plan/api/schema-rooms";
import { CONTROLS } from "./model-identity";

const CLAUDE_MENTION = /(?<![\p{L}\p{N}\p{M}_@])@claude(?![\p{L}\p{N}\p{M}_@]|\.[\p{L}\p{N}_])/giu;
/** An `@name`; read after the `@claude` mentions are taken out, it names someone else. */
const NAME_MENTION = /(?<![\p{L}\p{N}\p{M}_@])@[\p{L}\p{N}]/u;

/**
 * Whether the sender's next untagged message continues a conversation with Claude: in a chat
 * that does not exist yet, while nobody else has written in it, and right after the sender's own
 * message to Claude. Once someone else has spoken the sender names Claude again, and a chat that
 * is wrapping up takes nothing for Claude. The server decides (`address.rs` `in_conversation`);
 * this is the same rule, so the composer can say what Send will do.
 */
export function inConversation(
  chat: ChatRow | null,
  messages: MessageView[],
  me: string | undefined,
): boolean {
  if (chat === null) return true;
  if (chat.state === "wrapping_up") return false;
  const said = messages.filter(({ state }) => state !== "returned" && state !== "withdrawn");
  const last = said.at(-1);
  return (
    said.every(({ author }) => author.id === me) ||
    (last !== undefined && last.to_claude && last.author.id === me)
  );
}

/**
 * Whether the words address Claude, from an editor or owner: they say @claude as a whole word,
 * are a slash command, or continue a conversation with Claude (`withClaude`) and name no one
 * else. `clean` is what Claude is sent.
 */
export function address(text: string, canAddress: boolean, withClaude: boolean) {
  const clean = text.replace(CONTROLS, "").replace(CLAUDE_MENTION, "");
  const slash = canAddress && clean.trimStart().startsWith("/");
  const directed = canAddress && (text.search(CLAUDE_MENTION) !== -1 || slash);
  const addressed = directed || (canAddress && withClaude && !NAME_MENTION.test(clean));
  return { addressed, slash, clean };
}
