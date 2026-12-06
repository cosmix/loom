import { useAtomValue, useStore } from "jotai";
import { Paperclip } from "lucide-react";
import { useId } from "react";

import type { PersonView } from "@/plan/api/schema-person";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { hostedStoppingReasonAtom, serverInfoAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { PendingChips } from "./chips";
import { useClearFocusRequest, useComposerBox, useFileIntake } from "./composer-hooks";
import { ContextLine } from "./context-line";
import { draftAtom } from "./drafts";
import { roomDraft, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { MentionList, pickedMentionIds, useRoomMentions } from "./room-mentions";
import { RoomAttach } from "./room-attach";
import { useRoomSend } from "./room-send";
import { reportRoomTyping } from "./room-typing";
import { Untrusted } from "./visible-controls";

const KEYS = "Enter to send · Shift+Enter for a new line";
const TO_PEOPLE = "Message everyone on this feature — @name to mention someone";
const TO_CLAUDE = "Ask Claude — everyone here sees the reply";

type Submission = ReturnType<typeof useRoomSend>;
type RoomInputProps = { chat: ChatRow | null; target: RoomTarget; canAddress: boolean };
type RoomBoxProps = RoomInputProps & {
  /** Whether the next message goes to Claude: the placeholder and the switch show it. */
  toClaude: boolean;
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

function RoomMessageBox({ chat, canAddress, target, toClaude, submission, foot }: RoomBoxProps) {
  const store = useStore();
  const draft = useDraftText(target);
  const { text } = draft;
  const field = useComposerBox(text);
  useClearFocusRequest();
  const mentions = useRoomMentions(text, canAddress, field, draft.mention);
  return (
    <div className="chat-composer-line chat-room-field">
      <textarea
        ref={field}
        aria-label="Message"
        placeholder={toClaude ? TO_CLAUDE : TO_PEOPLE}
        aria-describedby={foot}
        aria-controls={mentions.entries.length ? mentions.id : undefined}
        aria-activedescendant={
          mentions.active >= 0 ? `${mentions.id}-${mentions.active}` : undefined
        }
        className="chat-composer-field font-sans"
        rows={2}
        value={text}
        onBlur={mentions.close}
        onChange={(event) => {
          const { value, selectionStart } = event.currentTarget;
          draft.type(value);
          mentions.search(value, selectionStart);
          if (chat && value.trim()) reportRoomTyping(store, chat.id);
        }}
        onKeyDown={(event) => {
          if (mentions.onKeyDown(event)) return;
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          if (!submission.reason) submission.send();
        }}
      />
      <MentionList menu={mentions} field={field} />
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
 * The switch that sends the next message to Claude. Off, the message is for the people in the
 * chat. A native checkbox in the switch role, so it keeps its keyboard, its `checked` and its
 * `disabled`; room.css draws the track from them.
 */
function ToClaudeSwitch({
  checked,
  disabled,
  onChange,
}: {
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="chat-room-toggle">
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      to Claude
    </label>
  );
}

/** The fine lines under the box: Send's reason or the keys, then what the message will do. */
function RoomFoot({
  id,
  reason,
  opening,
}: {
  id: string;
  reason: string | null;
  opening: boolean;
}) {
  const sharesFiles = useAtomValue(draftAtom).attachments.some((item) => item.kind === "file");
  return (
    <div className="chat-composer-foot">
      <p id={id} className="chat-composer-hint" aria-live="polite">
        <Untrusted text={reason ?? KEYS} />
      </p>
      {opening && <p>Sending starts a chat with Claude</p>}
      {sharesFiles && <p>Everyone in this chat can open the files you attach</p>}
    </div>
  );
}

/**
 * The tools under the text: Attach at the start, then the switch (an editor's, once the chat
 * exists), and Send at the end with its word. Send's reason, when blocked, is the foot line.
 */
function RoomTools({ chat, target, canAddress, toClaude, submission, foot }: RoomBoxProps) {
  const store = useStore();
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const readOnly = !!useAtomValue(serverInfoAtom)?.read_only.length;
  return (
    <div className="chat-composer-actions chat-room-tools">
      <RoomAttach />
      {canAddress && chat && (
        <ToClaudeSwitch
          checked={toClaude}
          disabled={!!stopping || readOnly || chat.state === "wrapping_up"}
          onChange={(checked) =>
            store.set(roomDraftsAtom, target, (draft) => ({ ...draft, toClaude: checked }))
          }
        />
      )}
      <DisabledReason
        reason={submission.reason}
        reasonId={foot}
        look="primary"
        shape="pill"
        onClick={submission.send}
      >
        Send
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
  const draft = roomDraft(useAtomValue(roomDraftsAtom), target);
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const submission = useRoomSend(chat, target);
  const { dragging, ...intake } = useFileIntake();
  const foot = useId();
  // A chat's first message always goes to Claude; after that the switch decides.
  const toClaude = canAddress && !stopping && (chat === null || draft.toClaude);
  const shared = { chat, target, canAddress, toClaude, submission, foot };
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
        <RoomMessageBox {...shared} />
        <RoomTools {...shared} />
        {dragging && (
          <p className="chat-drop-target">
            <Paperclip size={16} aria-hidden="true" />
            Drop to attach
          </p>
        )}
      </div>
      <RoomFoot id={foot} reason={submission.reason} opening={chat === null} />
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
