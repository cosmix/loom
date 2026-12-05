import { useAtomValue, useStore } from "jotai";
import { ArrowUp } from "lucide-react";
import { useId } from "react";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { hostedStoppingReasonAtom, serverInfoAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { PendingChips } from "./chips";
import { useClearFocusRequest, useComposerBox } from "./composer-hooks";
import { ContextLine } from "./context-line";
import { roomDraft, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { MentionList, pickedMentionIds, useRoomMentions } from "./room-mentions";
import { RoomAttachDocument } from "./room-attach-document";
import { useRoomSend } from "./room-send";
import { reportRoomTyping } from "./room-typing";
import { Untrusted } from "./visible-controls";

function RoomMessageBox({
  chat,
  target,
  canAddress,
  submission,
  foot,
}: {
  chat: ChatRow | null;
  target: RoomTarget;
  canAddress: boolean;
  submission: ReturnType<typeof useRoomSend>;
  foot: string;
}) {
  const store = useStore();
  const { text } = roomDraft(useAtomValue(roomDraftsAtom), target);
  const field = useComposerBox(text);
  useClearFocusRequest();
  const mentions = useRoomMentions(text, canAddress, field, (value, person) => {
    store.set(roomDraftsAtom, target, (draft) => ({
      ...draft,
      text: value,
      mentions: person
        ? [...draft.mentions.filter(({ id }) => id !== person.id), person]
        : draft.mentions,
    }));
  });
  return (
    <div className="chat-room-field">
      <textarea
        ref={field}
        aria-label="Message"
        aria-describedby={foot}
        aria-controls={mentions.entries.length ? mentions.id : undefined}
        aria-activedescendant={
          mentions.active >= 0 ? `${mentions.id}-${mentions.active}` : undefined
        }
        className="chat-composer-field font-sans"
        rows={1}
        value={text}
        onBlur={mentions.close}
        onChange={(event) => {
          const { value, selectionStart } = event.currentTarget;
          store.set(roomDraftsAtom, target, (draft) => {
            const kept = new Set(pickedMentionIds(value, draft.mentions));
            return {
              ...draft,
              text: value,
              mentions: draft.mentions.filter(({ id }) => kept.has(id)),
            };
          });
          mentions.search(value, selectionStart);
          if (chat && value.trim() && chat.state !== "wrapping_up")
            reportRoomTyping(store, chat.id);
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

function RoomRetries({ submission }: { submission: ReturnType<typeof useRoomSend> }) {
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

function RoomComposerInput({
  chat,
  target,
  canAddress,
}: {
  chat: ChatRow | null;
  target: RoomTarget;
  canAddress: boolean;
}) {
  const store = useStore();
  const { toClaude } = roomDraft(useAtomValue(roomDraftsAtom), target);
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const server = useAtomValue(serverInfoAtom);
  const submission = useRoomSend(chat, target);
  const foot = useId();
  return (
    <div className="chat-composer-input">
      <div className="chat-composer-box">
        <div className="chat-composer-attached">
          <ContextLine />
          <PendingChips documentsOnly />
        </div>
        <div className="chat-composer-line">
          <RoomMessageBox {...{ chat, target, canAddress, submission, foot }} />
          <div className="chat-composer-actions">
            <RoomAttachDocument />
            {canAddress && chat && (
              <label className="chat-room-toggle">
                <input
                  type="checkbox"
                  checked={toClaude && !stopping}
                  disabled={
                    !!stopping || !!server?.read_only.length || chat.state === "wrapping_up"
                  }
                  onChange={(event) => {
                    const checked = event.currentTarget.checked;
                    store.set(roomDraftsAtom, target, (draft) => ({ ...draft, toClaude: checked }));
                  }}
                />
                to Claude
              </label>
            )}
            <DisabledReason
              reason={submission.reason}
              reasonId={foot}
              look="primary"
              shape="round"
              onClick={submission.send}
            >
              <ArrowUp size={15} aria-hidden="true" />
              <span className="sr-only">Send</span>
            </DisabledReason>
          </div>
        </div>
      </div>
      <p id={foot} className="chat-composer-hint" aria-live="polite">
        <Untrusted
          text={submission.reason ?? (chat ? "Enter to send" : "Sending starts a chat with Claude")}
        />
      </p>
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
