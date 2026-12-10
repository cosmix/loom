import { atom, useAtomValue, useStore } from "jotai";
import { useMemo } from "react";

import type { Attachment } from "@/plan/api/schema-chat";
import type { ChatRow } from "@/plan/api/schema-rooms";
import type { ChatAttachment, FileDraft } from "@/plan/attachments";
import { isDocumentDraft, type FindingsDraft } from "@/plan/attachments/types";
import { newId } from "@/plan/id";
import { pickedMentionIds } from "@/plan/mentions/mention-text";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import {
  authorBlockReasonAtom,
  canAuthorAtom,
  connectionPhaseAtom,
  hostedStoppingReasonAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { commandsAtom } from "@/plan/state/commands-atom";
import type { Store } from "@/state/store";
import { roomAttachmentFields, toAttachmentInput } from "./commands";
import { asDelivered, commandsForSend, fetchContext, quoteFits } from "./composer-hooks";
import { cappedTargetAtom } from "./attach-target";
import { contextWish } from "./context-attach";
import { messageProblem } from "./message-problem";
import { sessionAtom } from "./model";
import { roomListsAtom, roomSnapshotAtom } from "./room-model";
import { address, inConversation } from "./room-address";
import { readerIdAtom, roomAudienceAtom } from "./room-audience";
import {
  roomDraftAtom,
  roomDraftsAtom,
  roomTargetKey,
  type RoomDraft,
  type RoomTarget,
} from "./room-drafts";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { roomPostAttemptsAtom, sendRoomPost, type RoomPost } from "./room-posts";

type Reader = Pick<Store, "get">;

const preparingAtom = atom<ReadonlySet<string>>(new Set<string>());

/** Why this reader may not post here at all: a role among people, the holder of a solo planner. */
function accessBlock(store: Reader, chat: ChatRow | null, feature: string): string | null {
  if (store.get(roomAudienceAtom) === "claude") {
    if (store.get(canAuthorAtom)) return null;
    return store.get(authorBlockReasonAtom) ?? "Posting is unavailable";
  }
  const role = store.get(roleForFeatureAtom)(feature);
  if (!store.get(serverInfoAtom)?.hosted || !(role === "commenter" || canEditRole(role)))
    return "Posting is unavailable";
  return chat === null && !canEditRole(role) ? ROOM_START_ROLE_NOTE : null;
}

function postBlock(
  store: Reader,
  chat: ChatRow | null,
  feature: string,
  addressed: boolean,
): string | null {
  const refused = accessBlock(store, chat, feature);
  if (refused) return refused;
  // Messages to people still reach the room while it wraps up; only ones addressed to Claude wait.
  if (chat?.state === "wrapping_up" && addressed) return "This chat is ending";
  if (chat?.state === "ended") return "This chat has ended";
  const restarting = store.get(hostedStoppingReasonAtom);
  if (restarting) return restarting;
  if (store.get(connectionPhaseAtom) !== "open") return "Not connected; the message is kept";
  return addressed ? (store.get(serverInfoAtom)?.read_only[0]?.message ?? null) : null;
}

/** The chat as the store holds it now: the row a send was pressed on can have ended since. */
function chatNow(store: Reader, chat: ChatRow | null): ChatRow | null {
  if (!chat) return null;
  const room = store.get(roomSnapshotAtom);
  if (room?.chat.id === chat.id) return room.chat;
  const rows = store.get(roomListsAtom).get(chat.feature);
  return rows?.find((row) => row.id === chat.id) ?? chat;
}

/** A file or findings chip as the transcript shows it; a file's size and type stay in the draft. */
function shownAs(item: FileDraft | FindingsDraft): Attachment {
  const delivered = asDelivered(toAttachmentInput(item));
  if (item.kind !== "file") return delivered;
  const { id, name, media_type, bytes } = item;
  return { ...delivered, file: { id, name, media_type, bytes } };
}

/**
 * What the post carries for the drafted attachments, and the same as the transcript shows them
 * (`shown`) until the room's own record arrives. Documents go first: a comment thread names its
 * document by index, and neither an uploaded file nor a findings scope carries one.
 */
function attachmentsOf(attached: ChatAttachment[]) {
  const documents = attached.filter(isDocumentDraft);
  const others = attached.filter((item) => item.kind === "file" || item.kind === "findings");
  const fields = roomAttachmentFields(documents);
  const attachmentFields: Pick<RoomPost, "attachments" | "threads"> = {
    ...fields,
    attachments: [...fields.attachments, ...others.map((item) => toAttachmentInput(item))],
  };
  const shown: Attachment[] = [...fields.attachments.map(asDelivered), ...others.map(shownAs)];
  return { attachmentFields, shown };
}

/** Who the drafted words are for: every message of a solo chat is for Claude. */
function addressing(store: Reader, chat: ChatRow | null, target: RoomTarget, text: string) {
  const solo = store.get(roomAudienceAtom) === "claude";
  const canAddress = canEditRole(store.get(roleForFeatureAtom)(target.feature));
  const room = store.get(roomSnapshotAtom);
  const said = room !== null && room.chat.id === chat?.id ? room.messages : [];
  const reader = store.get(readerIdAtom) ?? store.get(youAtom)?.public_id;
  // Only an explicit address reaches a Claude that is unavailable (and meets `postBlock`).
  const claudeAvailable = !store.get(serverInfoAtom)?.read_only.length;
  const withClaude = claudeAvailable && inConversation(chat, said, reader);
  // Slash commands from a commenter are ordinary people messages.
  const { addressed, slash, clean } = address(text, canAddress, withClaude);
  return {
    addressed: solo || addressed,
    slash,
    clean,
    withClaude: canAddress && withClaude,
  };
}

function prepare(store: Reader, chat: ChatRow | null, target: RoomTarget) {
  const draft = store.get(roomDraftAtom(target));
  const { attachmentFields, shown } = attachmentsOf(draft.attachments);
  const docs = attachmentFields.attachments;
  const { addressed, slash, clean, withClaude } = addressing(store, chat, target, draft.text);
  const commands = commandsForSend(store.get(sessionAtom), store.get(commandsAtom));
  const withDocuments = (attachments: typeof docs) =>
    messageProblem(slash ? clean : draft.text, attachments.map(asDelivered), commands, slash);
  const reason =
    postBlock(store, chat, target.feature, addressed) ??
    (!draft.text.trim() && !docs.length
      ? "Write a message or attach a passage"
      : withDocuments(docs));
  return {
    draft,
    attachmentFields,
    shown,
    addressed,
    reason,
    withDocuments,
    slash,
    withClaude,
  };
}

/** The post of what was drafted. */
function postOf(
  target: RoomTarget,
  current: ReturnType<typeof prepare>,
  page: Awaited<ReturnType<typeof fetchContext>>,
): RoomPost {
  const viewed = page && quoteFits(page) ? toAttachmentInput(page) : null;
  const { attachments } = current.attachmentFields;
  return {
    ...target,
    command: "post",
    plan: null,
    offer: null,
    client_id: newId(),
    text: current.draft.text,
    ...current.attachmentFields,
    // The page being read is offered apart from the attachments: the room gives a session an
    // unchanged page once, and a page nobody attached must not cost the send.
    ...(viewed && !current.withDocuments([...attachments, viewed]) ? { viewed } : {}),
    mentions: pickedMentionIds(current.draft.text, current.draft.mentions),
  };
}

/** Takes what was posted out of the target's draft; what changed meanwhile stays. */
function clearPosted(store: Store, target: RoomTarget, posted: RoomDraft): void {
  const sent = new Set(posted.attachments.map((item) => JSON.stringify(item)));
  store.set(roomDraftsAtom, target, (draft) => ({
    ...draft,
    ...(draft.text === posted.text ? { text: "", mentions: [] } : {}),
    attachments: draft.attachments.filter((item) => !sent.has(JSON.stringify(item))),
  }));
  if (store.get(cappedTargetAtom) === roomTargetKey(target)) store.set(cappedTargetAtom, null);
}

async function postDraft(store: Store, chat: ChatRow | null, target: RoomTarget): Promise<void> {
  const key = roomTargetKey(target);
  const you = store.get(youAtom);
  const current = prepare(store, chat, target);
  if (!you || current.reason || store.get(preparingAtom).has(key)) return;
  // The server stores a solo message under the reader id, so the echo reads as the reader's.
  const author = you.person ?? {
    id: store.get(readerIdAtom) ?? you.public_id,
    display_name: you.name,
  };
  if (chat === null && pendingOpening(store, target.feature)) return;
  store.set(preparingAtom, (all) => new Set(all).add(key));
  try {
    const wish =
      current.addressed && !current.slash
        ? contextWish(store, undefined, current.draft.attachments)
        : null;
    const page = wish && !wish.held ? await fetchContext(wish.path) : null;
    // Authoring can move and the chat can end while the page is fetched; the draft is then kept.
    if (postBlock(store, chatNow(store, chat), target.feature, current.addressed)) return;
    const post = postOf(target, current, page);
    clearPosted(store, target, current.draft);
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
  const preparedAtom = useMemo(
    () =>
      atom((get) => {
        const { reason, addressed, withClaude } = prepare({ get }, chat, {
          feature,
          chat: chatId,
        });
        return { reason, addressed, withClaude };
      }),
    [chat, feature, chatId],
  );
  const { reason, addressed, withClaude } = useAtomValue(preparedAtom);
  const blocked =
    preparing.has(roomTargetKey(target)) ||
    (chat === null && pendingOpening(store, target.feature));
  const failed = [...attempts.values()].filter(
    ({ post, state }) =>
      post.feature === target.feature && post.chat === target.chat && state.kind === "failed",
  );
  return {
    reason: blocked ? "Sending" : reason,
    /** Whether Claude will answer the draft once sent: what the composer says before Send. */
    asks: addressed,
    /** Whether an untagged message that names no one goes to Claude: the empty box says so. */
    withClaude,
    send: () => void postDraft(store, chat, target),
    failed,
    resendReason: (addressed: boolean) =>
      blocked ? "Sending" : postBlock(store, chat, feature, addressed),
    resend: (attempt: (typeof failed)[number]) =>
      sendRoomPost(store, attempt.post, attempt.author, attempt.addressed, attempt.shown),
  };
}
