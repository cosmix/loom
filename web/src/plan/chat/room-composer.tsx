import { useAtomValue, useStore } from "jotai";
import { Paperclip } from "lucide-react";
import { useId } from "react";

import type { PersonView } from "@/plan/api/schema-person";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { MentionList } from "@/plan/mentions/mention-list";
import { pickedMentionIds } from "@/plan/mentions/mention-text";
import { useMentions } from "@/plan/mentions/use-mentions";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { PendingChips } from "./chips";
import { useClearFocusRequest, useComposerBox, useFileIntake } from "./composer-hooks";
import { ContextLine } from "./context-line";
import { draftAtom } from "./drafts";
import { roomDraft, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { RoomAttach } from "./room-attach";
import { addressesClaude, useRoomSend } from "./room-send";
import { reportRoomTyping } from "./room-typing";
import { Untrusted } from "./visible-controls";

const KEYS = "Enter to send · Shift+Enter for a new line";
const PLACEHOLDER = "Message everyone here. @claude asks Claude, @name mentions a person";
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
  const { text } = roomDraft(useAtomValue(roomDraftsAtom), target);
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
  const mentions = useMentions({
    field,
    text,
    claude: canAddress,
    side: "top",
    onPick: draft.mention,
  });
  return (
    <div className="chat-composer-line chat-room-field">
      <textarea
        ref={field}
        aria-label="Message"
        placeholder={PLACEHOLDER}
        aria-describedby={foot}
        {...mentions.fieldProps}
        className="chat-composer-field font-sans"
        rows={2}
        value={text}
        onChange={(event) => {
          const { value } = event.currentTarget;
          draft.type(value);
          mentions.sync(event.currentTarget);
          if (chat && value.trim()) reportRoomTyping(store, chat.id);
        }}
        onKeyDown={(event) => {
          if (mentions.onKeyDown(event)) return;
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          if (!submission.reason) submission.send();
        }}
      />
      <MentionList menu={mentions} />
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
 * The fine lines under the box. The first is Send's reason while it is blocked; else, when the
 * words address Claude, that Claude will answer; else the keys. Then what the message shares.
 */
function RoomFoot({ id, reason, asks }: { id: string; reason: string | null; asks: boolean }) {
  const sharesFiles = useAtomValue(draftAtom).attachments.some((item) => item.kind === "file");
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
 * The tools under the text: Attach at the start and Send at the end. Send says what pressing it
 * does: "Ask Claude" once the words address Claude (`asks`), "Send" for a message to the people
 * here. Its reason, when blocked, is the foot line.
 */
function RoomTools({
  submission,
  foot,
  asks,
}: Pick<RoomBoxProps, "submission" | "foot"> & { asks: boolean }) {
  return (
    <div className="chat-composer-actions chat-room-tools">
      <RoomAttach />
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
  const { text } = roomDraft(useAtomValue(roomDraftsAtom), target);
  const submission = useRoomSend(chat, target);
  const { dragging, ...intake } = useFileIntake();
  const foot = useId();
  const asks = addressesClaude(text, canAddress);
  return (
    <div className="chat-composer-input">
      <div
        className="chat-composer-box chat-room-box"
        data-dragging={dragging || undefined}
        {...intake}
      >
        <div className="chat-composer-attached">
          <ContextLine />
          <PendingChips />
        </div>
        <RoomMessageBox
          chat={chat}
          target={target}
          canAddress={canAddress}
          submission={submission}
          foot={foot}
        />
        <RoomTools submission={submission} foot={foot} asks={asks} />
        {dragging && (
          <p className="chat-drop-target">
            <Paperclip size={16} aria-hidden="true" />
            Drop to attach
          </p>
        )}
      </div>
      <RoomFoot id={foot} reason={submission.reason} asks={asks} />
      <RoomRetries submission={submission} />
    </div>
  );
}

export function RoomComposer({ chat, feature }: { chat: ChatRow | null; feature: string }) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const role = useAtomValue(roleForFeatureAtom)(feature);
  const canAddress = canEditRole(role);
  if (!hosted || chat?.state === "ended" || !(canAddress || (chat && role === "commenter")))
    return null;
  return (
    <RoomComposerInput
      chat={chat}
      target={{ feature, chat: chat?.id ?? null }}
      canAddress={canAddress}
    />
  );
}
