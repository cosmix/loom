import { atom, useAtomValue, useStore } from "jotai";
import { useMemo } from "react";

import type { Attachment } from "@/plan/api/schema-chat";
import type { ChatRow } from "@/plan/api/schema-rooms";
import type { ChatAttachment } from "@/plan/attachments";
import { newId } from "@/plan/id";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import {
  connectionPhaseAtom,
  hostedStoppingReasonAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { commandsAtom } from "@/plan/state/commands-atom";
import type { Store } from "@/state/store";
import { roomAttachmentFields, toAttachmentInput } from "./commands";
import { asDelivered, commandsForSend, fetchContext, quoteFits } from "./composer-hooks";
import { contextWish } from "./context-attach";
import { draftAtom } from "./drafts";
import { messageProblem } from "./message-problem";
import { sessionAtom } from "./model";
import { CONTROLS } from "./model-identity";
import { roomDraft, roomDraftsAtom, roomTargetKey, type RoomTarget } from "./room-drafts";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { pickedMentionIds } from "@/plan/mentions/mention-text";
import { roomPostAttemptsAtom, sendRoomPost, type RoomPost } from "./room-posts";

type Reader = Pick<Store, "get">;

const preparingAtom = atom<ReadonlySet<string>>(new Set<string>());

const CLAUDE_MENTION = /(?<![\p{L}\p{N}\p{M}_@])@claude(?![\p{L}\p{N}\p{M}_@]|\.[\p{L}\p{N}_])/giu;

/**
 * Whether the words address Claude: an editor's or owner's message that says @claude as a whole
 * word, or is a slash command. Nothing else does, a chat's first message included. `clean` is what
 * Claude is sent.
 */
function address(text: string, canAddress: boolean) {
  const clean = text.replace(CONTROLS, "");
  const addressed =
    canAddress && (text.search(CLAUDE_MENTION) !== -1 || clean.trimStart().startsWith("/"));
  return { addressed, clean: addressed ? clean.replace(CLAUDE_MENTION, "") : clean };
}

/** Whether Claude will answer `text` once sent: what the composer shows before Send is pressed. */
export function addressesClaude(text: string, canAddress: boolean): boolean {
  return address(text, canAddress).addressed;
}

function postBlock(
  store: Reader,
  chat: ChatRow | null,
  feature: string,
  addressed: boolean,
): string | null {
  const role = store.get(roleForFeatureAtom)(feature);
  if (!store.get(serverInfoAtom)?.hosted || !(role === "commenter" || canEditRole(role)))
    return "Posting is unavailable";
  if (chat === null && !canEditRole(role)) return ROOM_START_ROLE_NOTE;
  // Messages to people still reach the room while it wraps up; only ones addressed to Claude wait.
  if (chat?.state === "wrapping_up" && addressed) return "This chat is ending";
  if (chat?.state === "ended") return "This chat has ended";
  const restarting = store.get(hostedStoppingReasonAtom);
  if (restarting) return restarting;
  if (store.get(connectionPhaseAtom) !== "open") return "Not connected; the message is kept";
  return addressed ? (store.get(serverInfoAtom)?.read_only[0]?.message ?? null) : null;
}

/**
 * What the post carries for the drafted attachments, and the same as the transcript shows them
 * (`shown`) until the room's own record arrives. Documents go first: a comment thread names its
 * document by index, and an uploaded file never carries one.
 */
function attachmentsOf(attached: ChatAttachment[]) {
  const documents = attached.filter((item) => item.kind !== "file");
  const files = attached.filter((item) => item.kind === "file");
  const fields = roomAttachmentFields(documents);
  const attachmentFields: Pick<RoomPost, "attachments" | "threads"> = {
    ...fields,
    attachments: [...fields.attachments, ...files.map((file) => toAttachmentInput(file))],
  };
  const shown: Attachment[] = [
    ...fields.attachments.map(asDelivered),
    ...files.map(({ id, name, media_type, bytes }) => ({
      ...asDelivered({ kind: "file", id, name }),
      file: { id, name, media_type, bytes },
    })),
  ];
  return { attachmentFields, shown };
}

function prepare(store: Reader, chat: ChatRow | null, target: RoomTarget) {
  const draft = roomDraft(store.get(roomDraftsAtom), target);
  const attached = store.get(draftAtom).attachments;
  const { attachmentFields, shown } = attachmentsOf(attached);
  const docs = attachmentFields.attachments;
  const canAddress = canEditRole(store.get(roleForFeatureAtom)(target.feature));
  const { addressed, clean } = address(draft.text, canAddress);
  const commands = commandsForSend(store.get(sessionAtom), store.get(commandsAtom));
  // Slash commands from a commenter are ordinary people messages.
  const slash = addressed && clean.trimStart().startsWith("/");
  const withDocuments = (attachments: typeof docs) =>
    messageProblem(slash ? clean : draft.text, attachments.map(asDelivered), commands, slash);
  const reason =
    postBlock(store, chat, target.feature, addressed) ??
    (!draft.text.trim() && !docs.length
      ? "Write a message or attach a passage"
      : withDocuments(docs));
  return {
    draft,
    attached,
    attachmentFields,
    shown,
    addressed,
    reason,
    withDocuments,
    clean,
  };
}

async function postDraft(store: Store, chat: ChatRow | null, target: RoomTarget): Promise<void> {
  const key = roomTargetKey(target);
  const you = store.get(youAtom);
  const current = prepare(store, chat, target);
  if (!you || current.reason || store.get(preparingAtom).has(key)) return;
  const author = you.person ?? { id: you.public_id, display_name: you.name };
  if (chat === null && pendingOpening(store, target.feature)) return;
  store.set(preparingAtom, (all) => new Set(all).add(key));
  try {
    const wish =
      current.addressed && !current.clean.trimStart().startsWith("/") ? contextWish(store) : null;
    const viewed = wish && !wish.held ? await fetchContext(wish.path) : null;
    const attachment = viewed && quoteFits(viewed) ? toAttachmentInput(viewed) : null;
    const { attachments } = current.attachmentFields;
    // Appending context preserves the indexes of the drafted attachments.
    const withViewed = attachment ? [...attachments, attachment] : attachments;
    const post: RoomPost = {
      ...target,
      command: "post",
      plan: null,
      offer: null,
      client_id: newId(),
      text: current.draft.text,
      ...current.attachmentFields,
      attachments: current.withDocuments(withViewed) ? attachments : withViewed,
      mentions: pickedMentionIds(current.draft.text, current.draft.mentions),
    };
    store.set(roomDraftsAtom, target, (draft) =>
      draft === current.draft ? { ...draft, text: "", mentions: [] } : draft,
    );
    store.set(draftAtom, (draft) => ({
      ...draft,
      attachments: draft.attachments.filter(
        (item) => !current.attached.some((sent) => sent === item),
      ),
    }));
    sendRoomPost(store, post, author, current.addressed, current.shown);
  } finally {
    store.set(preparingAtom, (all) => {
      const remaining = new Set(all);
      remaining.delete(key);
      return remaining;
    });
  }
}

function pendingOpening(store: Store, feature: string): boolean {
  return [...store.get(roomPostAttemptsAtom).values()].some(
    ({ post, state }) => post.feature === feature && post.chat == null && state.kind === "pending",
  );
}

export function useRoomSend(chat: ChatRow | null, target: RoomTarget) {
  const store = useStore();
  const preparing = useAtomValue(preparingAtom);
  const attempts = useAtomValue(roomPostAttemptsAtom);
  const { feature, chat: chatId } = target;
  const reasonAtom = useMemo(
    () => atom((get) => prepare({ get }, chat, { feature, chat: chatId }).reason),
    [chat, feature, chatId],
  );
  const reason = useAtomValue(reasonAtom);
  const blocked =
    preparing.has(roomTargetKey(target)) ||
    (chat === null && pendingOpening(store, target.feature));
  const failed = [...attempts.values()].filter(
    ({ post, state }) =>
      post.feature === target.feature && post.chat === target.chat && state.kind === "failed",
  );
  return {
    reason: blocked ? "Sending" : reason,
    send: () => void postDraft(store, chat, target),
    failed,
    resendReason: (addressed: boolean) =>
      blocked ? "Sending" : postBlock(store, chat, feature, addressed),
    resend: (attempt: (typeof failed)[number]) =>
      sendRoomPost(store, attempt.post, attempt.author, attempt.addressed, attempt.shown),
  };
}
