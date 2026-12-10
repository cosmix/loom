import { atom, useAtom, useAtomValue, useStore } from "jotai";
import { useEffect, useRef } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogTitle } from "@/components/ui/dialog";
import type { ChatRow, RoomCommand } from "@/plan/api/schema-rooms";
import { newId } from "@/plan/id";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import {
  authorBlockReasonAtom,
  canAuthorAtom,
  hostedStoppingReasonAtom,
  planSocketAtom,
  serverInfoAtom,
} from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { offerErrorAtom } from "./offer-error";
import type { OfferStart } from "./offer-flow";
import { roomAudienceAtom } from "./room-audience";
import { roomListsAtom, roomPostResultsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { roomFeatureAtom } from "./room-panel-state";
import { revealChat } from "./sheet-state";
import { Untrusted } from "./visible-controls";

export const ROOM_START_ROLE_NOTE = "Editors and owners start chats";

type Offer = OfferStart & { feature: string };
type Choice = { offer: Offer; chat: ChatRow };
type Post = Extract<RoomCommand, { command: "post" }>;
type Attempt = { post: Post; pending: boolean };
const choiceAtom = atom<Choice | null>(null);
const attemptAtom = atom<Attempt | null>(null);

function sendOffer(store: Store, post: Post): void {
  if (store.get(roomFeatureAtom) !== post.feature) return;
  if (!canEditRole(store.get(roleForFeatureAtom)(post.feature))) return;
  // A solo planner's writes follow its authoring holder, whose block names that holder.
  const solo = store.get(roomAudienceAtom) === "claude";
  const blocked = solo
    ? store.get(authorBlockReasonAtom)
    : (store.get(hostedStoppingReasonAtom) ?? store.get(serverInfoAtom)?.read_only[0]?.message);
  if (blocked) {
    store.set(offerErrorAtom, blocked);
    revealChat(store);
    return;
  }
  if (solo && !store.get(canAuthorAtom)) return;
  store.set(offerErrorAtom, null);
  const pending = store.get(planSocketAtom)?.send({ type: "chat", ...post }) ?? false;
  store.set(attemptAtom, { post, pending });
  revealChat(store);
}

function startAnother(store: Store, offer: Offer): void {
  if (!canEditRole(store.get(roleForFeatureAtom)(offer.feature))) return;
  const prior = store.get(attemptAtom);
  if (prior?.pending) return;
  const text = offer.text ?? "";
  const retry =
    prior?.post.feature === offer.feature &&
    prior.post.offer === offer.offer &&
    prior.post.text === text;
  sendOffer(
    store,
    retry
      ? prior.post
      : {
          command: "post",
          chat: null,
          feature: offer.feature,
          plan: null,
          offer: offer.offer,
          client_id: newId(),
          text,
          attachments: [],
        },
  );
}

/** Returns whether this offer belongs to a feature's room flow. */
export function chooseRoomOffer(store: Store, start: OfferStart): boolean {
  const feature = store.get(roomFeatureAtom);
  if (feature === null || (start.feature !== undefined && start.feature !== feature)) return false;
  if (!canEditRole(store.get(roleForFeatureAtom)(feature))) return true;
  const current = store.get(roomSnapshotAtom)?.chat;
  const chats =
    store
      .get(roomListsAtom)
      .get(feature)
      ?.filter((row) => row.id !== current?.id) ?? [];
  const chat = [current, ...chats].find(
    (row) => row?.feature === feature && row.offer === start.offer && row.state !== "ended",
  );
  const offer = { ...start, feature };
  if (chat) store.set(choiceAtom, { offer, chat });
  else startAnother(store, offer);
  return true;
}

function OfferChoice({ choice, dismiss }: { choice: Choice; dismiss: () => void }) {
  const store = useStore();
  const opener = useRef<HTMLElement | null>(null);
  const primary = useRef<HTMLButtonElement>(null);
  const { chat, offer } = choice;
  const role = useAtomValue(roleForFeatureAtom)(offer.feature);
  const topic = chat.name.replace(/^loom plan:\s*/i, "");
  const solo = useAtomValue(roomAudienceAtom) === "claude";
  const whose = solo ? "A chat" : chat.started_by.display_name + "'s chat";
  const join = () => {
    store.set(selectRoomAtom, chat.id);
    revealChat(store);
    dismiss();
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) dismiss();
      }}
    >
      <DialogContent
        aria-describedby={undefined}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          opener.current =
            document.activeElement instanceof HTMLElement ? document.activeElement : null;
          primary.current?.focus();
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          const focus = opener.current?.isConnected
            ? opener.current
            : document.querySelector<HTMLElement>("[data-chat-heading]");
          focus?.focus();
        }}
      >
        <DialogTitle>
          <Untrusted text={`${whose} on ${topic} is live. Join it, or start another?`} />
        </DialogTitle>
        <DialogFooter>
          {role === "commenter" && <p className="plan-fine">{ROOM_START_ROLE_NOTE}</p>}
          {canEditRole(role) && (
            <Button
              variant="outline"
              onClick={() => {
                dismiss();
                startAnother(store, offer);
              }}
            >
              Start another
            </Button>
          )}
          <Button onClick={join} ref={primary}>
            Join
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function useOfferReceipt(): void {
  const store = useStore();
  const [attempt, setAttempt] = useAtom(attemptAtom);
  const results = useAtomValue(roomPostResultsAtom);
  const result = attempt ? results.get(attempt.post.client_id) : undefined;
  useEffect(() => {
    if (!attempt) return;
    if (result?.room === "accepted") {
      if (store.get(roomFeatureAtom) === attempt.post.feature) {
        store.set(selectRoomAtom, result.chat);
      } else {
        store.get(planSocketAtom)?.send({ type: "chat", command: "close", chat: result.chat });
      }
      setAttempt(null);
    } else if (result?.room === "not_sent") {
      if (store.get(roomFeatureAtom) === attempt.post.feature)
        store.set(offerErrorAtom, result.reason);
      setAttempt(null);
    } else if (attempt.pending) {
      const timer = window.setTimeout(() => setAttempt({ ...attempt, pending: false }), 5000);
      return () => window.clearTimeout(timer);
    }
  }, [store, attempt, result, setAttempt]);
}

export function RoomOfferHost() {
  const [choice, setChoice] = useAtom(choiceAtom);
  const feature = useAtomValue(roomFeatureAtom);
  useOfferReceipt();
  useEffect(() => {
    if (choice && choice.offer.feature !== feature) setChoice(null);
  }, [choice, feature, setChoice]);
  return choice && choice.offer.feature === feature ? (
    <OfferChoice choice={choice} dismiss={() => setChoice(null)} />
  ) : null;
}

export function RoomOfferStatus({ feature }: { feature: string }) {
  const attempt = useAtomValue(attemptAtom);
  const store = useStore();
  const mayStart = canEditRole(useAtomValue(roleForFeatureAtom)(feature));
  if (!mayStart || attempt?.post.feature !== feature) return null;
  return (
    <div role="status" className="chat-room-offer-status">
      <span>{attempt.pending ? "Starting chat…" : "Not sent"}</span>
      {!attempt.pending && (
        <button
          type="button"
          className="chat-link-button"
          onClick={() => sendOffer(store, attempt.post)}
        >
          Resend
        </button>
      )}
    </div>
  );
}
