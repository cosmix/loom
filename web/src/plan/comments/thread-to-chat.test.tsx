import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, type ThreadView } from "@/plan/api/schema-comments";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { pendingAttachmentsAtom } from "@/plan/attachments/atoms";
import { sourceAttachment } from "@/plan/attachments/source-attachment";
import { attachTo } from "@/plan/chat/attach-target";
import { installPanelLifecycle, media, storeFor } from "@/plan/chat/panel-test-kit";
import { RoomComposer } from "@/plan/chat/room-composer";
import { refillRoomDraftAtom } from "@/plan/chat/room-drafts";
import { selectRoomAtom } from "@/plan/chat/room-model";
import { receiveRoomPostFailure, settleRoomPost } from "@/plan/chat/room-posts";
import { screenAtom } from "@/plan/chat/screen";
import { chatSheetOpenAtom } from "@/plan/chat/sheet-state";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { CommentThread } from "./thread";

const [thread] = commentsViewSchema.parse(fixture).threads;
const hosted = serverInfoSchema.parse(hostedFixture);
const chat: ChatRow = {
  id: "room",
  feature: thread.feature,
  name: "Discussion",
  state: "idle",
  offer: null,
  people: [],
  started_by: thread.created_by,
  started_at: thread.created_at,
  last_message_at: thread.created_at,
  last_message: null,
  ended_by: null,
  ended_at: null,
};

installPanelLifecycle();

function mount(role: FeatureRole, given: ThreadView, { solo = false, composer = false } = {}) {
  const store = storeFor();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, { ...hosted, hosted: solo ? null : hosted.hosted });
  store.set(youAtom, hosted.you);
  store.set(featureRolesAtom, new Map([[thread.feature, role]]));
  store.set(planSocketAtom, fake.socket);
  // With a composer, the screen is the thread's feature with the chat open on it.
  if (composer) {
    store.set(screenAtom, { feature: thread.feature, plan: null });
    store.set(selectRoomAtom, chat.id);
  }
  render(
    <Provider store={store}>
      <MemoryRouter>
        <CommentThread thread={given} />
        {composer && <RoomComposer chat={chat} feature={thread.feature} />}
      </MemoryRouter>
    </Provider>,
  );
  const posts = () =>
    fake.sent.filter((message) => message.type === "chat" && message.command === "post");
  return { store, posts };
}

it.each([
  ["owner", true],
  ["editor", true],
  ["commenter", false],
  ["viewer", false],
] as const)("test_show_add_to_chat_for_hosted_%s", (role, shown) => {
  mount(role, thread);
  expect(screen.queryByRole("button", { name: "Add to chat" }) !== null).toBe(shown);
});

it("test_hide_add_to_chat_for_solo_owner", () => {
  mount("owner", thread, { solo: true });
  expect(screen.queryByRole("button", { name: "Add to chat" })).toBeNull();
});

it.each(["document", "passage_removed"] as const)(
  "test_add_document_without_a_passage_for_%s_thread",
  (placement) => {
    const anchors =
      placement === "document"
        ? []
        : thread.anchors.map((anchor) => ({ ...anchor, placement: "passage_removed" as const }));
    const { store } = mount("editor", { ...thread, placement, anchors });
    fireEvent.click(screen.getByRole("button", { name: "Add to chat" }));
    expect(store.get(pendingAttachmentsAtom)).toEqual([
      { ...sourceAttachment(thread.doc_path, ""), thread: thread.id },
    ]);
  },
);

it("test_hide_add_to_chat_for_removed_document", () => {
  mount("editor", { ...thread, placement: "document_removed" });
  expect(screen.queryByRole("button", { name: "Add to chat" })).toBeNull();
});

function addPlainAttachment(store: ReturnType<typeof storeFor>, name: string) {
  act(() => void attachTo(store, sourceAttachment(`doc/product/alpha/${name}.md`, name)));
}

function acceptPost(store: ReturnType<typeof storeFor>, client_id: string) {
  act(() => settleRoomPost(store, { room: "accepted", chat: chat.id, client_id, id: client_id }));
}

it("test_post_and_resend_thread_at_its_index_after_an_earlier_chip_is_removed", () => {
  media(false);
  const { store, posts } = mount("editor", thread, { composer: true });
  addPlainAttachment(store, "earlier");
  fireEvent.click(screen.getByRole("button", { name: "Add to chat" }));
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  expect(screen.getByText("Comment thread")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Remove earlier.md" }));
  fireEvent.click(screen.getByRole("button", { name: "Send" }));

  const [first] = posts();
  expect(first).toMatchObject({
    attachments: [{ kind: "source", path: thread.doc_path, quote: thread.anchors[0].quote }],
    threads: [{ attachment: 0, thread: thread.id }],
  });
  expect(JSON.stringify(first)).not.toContain(thread.comments[0].body);
  act(() =>
    receiveRoomPostFailure(store, { client_id: first.client_id, ok: false, error: "Refused" }),
  );
  expect(screen.getByText("Not sent")).toBeTruthy();
  addPlainAttachment(store, "later");
  fireEvent.click(screen.getByRole("button", { name: "Resend" }));
  expect(posts()).toEqual([first, first]);
  acceptPost(store, first.client_id);

  const person = hosted.you.person?.id ?? "";
  act(() =>
    store.set(refillRoomDraftAtom, { feature: chat.feature, chat: chat.id }, person, [
      { person, message: "reclaimed", text: "Reclaimed message" },
    ]),
  );
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  const [, , reclaimed] = posts();
  expect(reclaimed).toMatchObject({
    text: "Reclaimed message",
    attachments: [{ path: "doc/product/alpha/later.md" }],
  });
  expect(reclaimed).not.toHaveProperty("threads");
  acceptPost(store, reclaimed.client_id);
});

it("test_show_server_reason_when_thread_is_too_long", () => {
  media(false);
  const { store, posts } = mount("editor", thread, { composer: true });
  fireEvent.click(screen.getByRole("button", { name: "Add to chat" }));
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  const [post] = posts();
  const error =
    "The comment thread is too long to add to chat: 2803 characters with the passage " +
    "(maximum 2000). Remove the thread or attach a shorter passage.";
  act(() => receiveRoomPostFailure(store, { client_id: post.client_id, ok: false, error }));
  expect(screen.getByText("Not sent")).toBeTruthy();
  expect(screen.getByText(error)).toBeTruthy();
});

it("test_remove_thread_chip_before_posting", () => {
  const { store, posts } = mount("editor", thread, { composer: true });
  fireEvent.click(screen.getByRole("button", { name: "Add to chat" }));
  addPlainAttachment(store, "other");
  fireEvent.click(screen.getByRole("button", { name: "Remove section_01.md" }));
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  const [post] = posts();
  expect(post.attachments).toMatchObject([{ path: "doc/product/alpha/other.md" }]);
  expect(post).not.toHaveProperty("threads");
  acceptPost(store, post.client_id);
});
