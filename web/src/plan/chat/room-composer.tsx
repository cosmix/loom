import { useAtomValue, useStore } from "jotai";
import { Paperclip } from "lucide-react";
import { useId } from "react";

import type { PersonView } from "@/plan/api/schema-person";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { MentionList } from "@/plan/mentions/mention-list";
import { pickedMentionIds } from "@/plan/mentions/mention-text";
import { useMentions } from "@/plan/mentions/use-mentions";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { canAuthorAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { useClearFocusRequest, useComposerBox, useFileIntake } from "./composer-hooks";
import { ContextLine } from "./context-line";
import { roomAudienceAtom } from "./room-audience";
import { RoomAttach } from "./room-attach";
import { RoomChips } from "./room-chips";
import { roomDraftAtom, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { useRoomSend } from "./room-send";
import { RoomStop } from "./room-stop";
import { reportRoomTyping } from "./room-typing";
import { Untrusted } from "./visible-controls";

const KEYS = "Enter to send · Shift+Enter for a new line";
/** The empty box says who an untagged message is for (`useRoomSend`'s `withClaude`) and how to choose. */
const PLACEHOLDER = {
  claude: "Message Claude. @name writes to a person instead",
  people: "Message everyone here. @claude asks Claude, @name mentions a person",
};
/** A solo chat has one author, and every message of it is for Claude. */
const SOLO_PLACEHOLDER = "Message Claude";
const CLAUDE_WILL_ANSWER = "Claude will answer in this chat";

type Submission = ReturnType<typeof useRoomSend>;
type RoomInputProps = { chat: ChatRow | null; target: RoomTarget; canAddress: boolean };
type RoomBoxProps = RoomInputProps & {
  submission: Submission;
  /** The id of the foot line, which describes the text box and a blocked Send. */
  foot: string;
};

/** The draft's words and the two ways they change: typing, and a mention picked from the list. */
function useDraftText(target: RoomTarget) {
  const store = useStore();
  const { text } = useAtomValue(roomDraftAtom(target));
  return {
    text,
    /** A picked person whose name left the text is no longer mentioned. */
    type: (value: string) =>
      store.set(roomDraftsAtom, target, (draft) => {
        const kept = new Set(pickedMentionIds(value, draft.mentions));
        return { ...draft, text: value, mentions: draft.mentions.filter(({ id }) => kept.has(id)) };
      }),
    mention: (value: string, person?: PersonView) =>
      store.set(roomDraftsAtom, target, (draft) => ({
        ...draft,
        text: value,
        mentions: person
          ? [...draft.mentions.filter(({ id }) => id !== person.id), person]
          : draft.mentions,
      })),
  };
}

function RoomMessageBox({ chat, canAddress, target, submission, foot }: RoomBoxProps) {
  const store = useStore();
  const draft = useDraftText(target);
  const { text } = draft;
  const field = useComposerBox(text);
  useClearFocusRequest();
  // A solo chat has no people to name and none to tell that its author types.
  const solo = useAtomValue(roomAudienceAtom) === "claude";
  const writes = useAtomValue(canAuthorAtom);
  const mentions = useMentions({
    field,
    text,
    claude: canAddress,
    disabled: solo,
    side: "top",
    onPick: draft.mention,
  });
  const hosted = submission.withClaude ? PLACEHOLDER.claude : PLACEHOLDER.people;
  return (
    <div className="chat-composer-line chat-room-field">
      <textarea
        ref={field}
        aria-label="Message"
        placeholder={solo ? SOLO_PLACEHOLDER : hosted}
        aria-describedby={foot}
        disabled={solo && !writes}
        {...(solo ? {} : mentions.fieldProps)}
        className="chat-composer-field font-sans"
        rows={2}
        value={text}
        onChange={(event) => {
          const { value } = event.currentTarget;
          draft.type(value);
          mentions.sync(event.currentTarget);
          if (!solo && chat && value.trim()) reportRoomTyping(store, chat.id);
        }}
        onKeyDown={(event) => {
          if (mentions.onKeyDown(event)) return;
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          if (!submission.reason) submission.send();
        }}
      />
      {!solo && <MentionList menu={mentions} />}
    </div>
  );
}

function RoomRetries({ submission }: { submission: Submission }) {
  return submission.failed.map((attempt) => (
    <div key={attempt.post.client_id} className="chat-room-retry">
      <div role="status">
        <strong>Not sent</strong>
        <p className="whitespace-pre-wrap break-words">
          <Untrusted text={attempt.post.text} />
        </p>
        {attempt.state.kind === "failed" && attempt.state.reason && (
          <Untrusted text={attempt.state.reason} />
        )}
      </div>
      <DisabledReason
        reason={submission.resendReason(attempt.addressed)}
        onClick={() => submission.resend(attempt)}
      >
        Resend
      </DisabledReason>
    </div>
  ));
}

/**
 * The fine lines under the box. The first is Send's reason while it is blocked; else, when a
 * message among people is for Claude, that Claude will answer; else the keys. Then what the message
 * shares with the chat's people.
 */
function RoomFoot({
  id,
  target,
  reason,
  asks,
}: {
  id: string;
  target: RoomTarget;
  reason: string | null;
  asks: boolean;
}) {
  const solo = useAtomValue(roomAudienceAtom) === "claude";
  const attached = useAtomValue(roomDraftAtom(target)).attachments;
  const sharesFiles = !solo && attached.some((item) => item.kind === "file");
  return (
    <div className="chat-composer-foot">
      <p
        id={id}
        className="chat-composer-hint"
        aria-live="polite"
        data-claude={!reason && asks ? "" : undefined}
      >
        <Untrusted text={reason ?? (asks ? CLAUDE_WILL_ANSWER : KEYS)} />
      </p>
      {sharesFiles && <p>Everyone in this chat can open the files you attach</p>}
    </div>
  );
}

/**
 * The tools under the text: Attach at the start and Send at the end, with the Stop button right
 * before Send while the chat's turn runs. Among people Send says what pressing it does: "Ask
 * Claude" when the message is for Claude (`asks`: it says `@claude`, is a slash command, or
 * continues the sender's conversation with Claude), "Send" for a message to the people here.
 * Where every message is for Claude it says "Send". Its reason, when blocked, is the foot line.
 */
function RoomTools({
  chat,
  target,
  submission,
  foot,
  asks,
}: Pick<RoomBoxProps, "chat" | "target" | "submission" | "foot"> & { asks: boolean }) {
  return (
    <div className="chat-composer-actions chat-room-tools">
      <RoomAttach target={target} reasonId={foot} />
      {chat && <RoomStop chat={chat} />}
      <DisabledReason
        reason={submission.reason}
        reasonId={foot}
        look="primary"
        shape="pill"
        onClick={submission.send}
      >
        {asks ? "Ask Claude" : "Send"}
      </DisabledReason>
    </div>
  );
}

/**
 * The room's bordered box: what the next message carries, the text, then the tools on a row of
 * their own. Files dropped or pasted anywhere on it attach, as in the solo composer, and "Drop to
 * attach" covers it from inside while a file is dragged over it.
 */
function RoomComposerInput({ chat, target, canAddress }: RoomInputProps) {
  const submission = useRoomSend(chat, target);
  const { dragging, ...intake } = useFileIntake(target);
  const foot = useId();
  // Where every message is for Claude, saying so on Send and under the box adds nothing.
  const solo = useAtomValue(roomAudienceAtom) === "claude";
  const asks = !solo && submission.asks;
  return (
    <div className="chat-composer-input">
      <div
        className="chat-composer-box chat-room-box"
        data-dragging={dragging || undefined}
        {...intake}
      >
        <div className="chat-composer-attached">
          <ContextLine />
          <RoomChips target={target} />
        </div>
        <RoomMessageBox
          chat={chat}
          target={target}
          canAddress={canAddress}
          submission={submission}
          foot={foot}
        />
        <RoomTools chat={chat} target={target} submission={submission} foot={foot} asks={asks} />
        {dragging && (
          <p className="chat-drop-target">
            <Paperclip size={16} aria-hidden="true" />
            Drop to attach
          </p>
        )}
      </div>
      <RoomFoot id={foot} target={target} reason={submission.reason} asks={asks} />
      <RoomRetries submission={submission} />
    </div>
  );
}

/**
 * Whether the reader gets a composer here: for a chat that has not ended. Among people it needs a
 * role that may post; a solo browser always gets one, off while another holds authoring.
 */
export function useRoomComposerShown(chat: ChatRow | null, feature: string): boolean {
  const solo = useAtomValue(roomAudienceAtom) === "claude";
  const role = useAtomValue(roleForFeatureAtom)(feature);
  if (chat?.state === "ended") return false;
  return solo || canEditRole(role) || (chat !== null && role === "commenter");
}

export function RoomComposer({ chat, feature }: { chat: ChatRow | null; feature: string }) {
  const canAddress = canEditRole(useAtomValue(roleForFeatureAtom)(feature));
  if (!useRoomComposerShown(chat, feature)) return null;
  return (
    <RoomComposerInput
      chat={chat}
      target={{ feature, chat: chat?.id ?? null }}
      canAddress={canAddress}
    />
  );
}
