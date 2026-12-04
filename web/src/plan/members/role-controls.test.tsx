import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { sessionViewSchema } from "@/plan/api/schema-chat";
import { docViewSchema } from "@/plan/api/schema-files";
import { traceViewSchema } from "@/plan/api/schema-trace";
import { AddToChat, type AttachmentDraft } from "@/plan/attachments";
import { snapshotAtom } from "@/plan/chat/model";
import { NewChatButton } from "@/plan/chat/start-chat";
import { StopControl } from "@/plan/chat/stop-control";
import { HeadingActions } from "@/plan/files/doc-heading-view";
import {
  desktopMedia,
  hostedInfo,
  storeWithServer,
  type Store,
} from "@/plan/hosted/hosted-core-contracts-kit";
import { registerOfferAction } from "@/plan/offers/actions";
import { OfferButton } from "@/plan/offers/offer-button";
import { registerSendToAuthor } from "@/plan/review/send-to-author";
import { authoringAtom, connectionAtom, planSocketAtom, stoppingAtom } from "@/plan/state/atoms";
import { Actions, Reopen } from "@/plan/trace/findings-controls";
import { SettleAllButton } from "@/plan/trace/settle-all";
import { SettleControl } from "@/plan/trace/settle-control";
import { traceAtom } from "@/plan/trace/state";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { featureRolesAtom, roleFeatureAtom, type FeatureRole } from "./role-atoms";

const doc = docViewSchema.parse(docFixture);
const trace = traceViewSchema.parse(traceFixture);
const path = "doc/product/demo/section_02.md";
const rect = { top: 0, left: 0, right: 10, bottom: 10, width: 10, height: 10 } as DOMRect;
const draft: AttachmentDraft = {
  kind: "source",
  path: doc.path,
  anchor: null,
  text: "Selected text",
  lines: null,
  stageId: null,
  hash: doc.hash,
};

function setup(role: FeatureRole) {
  desktopMedia();
  const store = storeWithServer(hostedInfo({ read_only: [] }));
  store.set(roleFeatureAtom, "demo");
  store.set(featureRolesAtom, new Map([["demo", role]]));
  store.set(connectionAtom, { phase: "open", lastMessageAt: null, everOpen: true });
  return store;
}

function addOtherHolder(store: Store) {
  store.set(authoringAtom, {
    holder: { public_id: "bo", name: "Bo", away_since: null, frees_at: null },
  });
}

function changeRole(store: Store, role: FeatureRole) {
  act(() => store.set(featureRolesAtom, new Map([["demo", role]])));
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function workingChat(store: Store) {
  store.set(snapshotAtom, {
    session: sessionViewSchema.parse({
      ...snapshotFixture.session,
      state: "working",
      kind: "authoring",
    }),
    turns: [],
    queue: [],
    previous: null,
  });
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  return socket;
}

function acknowledgeStop(socket: ReturnType<typeof workingChat>) {
  const command = socket.sent[0];
  expect(command).toMatchObject({ type: "chat", command: "interrupt" });
  if (command.type !== "chat") throw new Error("Expected an interrupt command");
  return act(async () => {
    socket.receive({
      type: "chat",
      frame: "result",
      client_id: command.client_id,
      ok: true,
      error: null,
    });
  });
}

it("test_document_and_chat_controls_follow_role_changes_while_stop_remains_available", async () => {
  const store = setup("editor");
  const socket = workingChat(store);
  // A holder from a solo session must not make the legacy suggestion control appear.
  addOtherHolder(store);
  const offer = {
    id: "write-vision",
    kind: "start_vision",
    label: "Write vision",
    target: null,
  } as const;
  const offOffer = registerOfferAction(offer.kind, vi.fn());
  const offSuggestion = registerSendToAuthor();
  try {
    render(
      <Provider store={store}>
        <MemoryRouter>
          <HeadingActions doc={doc} pressureActive={false} />
          <NewChatButton variant="head" />
          <OfferButton offer={offer} />
          <AddToChat draft={draft} rect={rect} onAdded={vi.fn()} />
          <StopControl />
        </MemoryRouter>
      </Provider>,
    );
    const names = ["Discuss", "New chat", "Write vision", "Add to chat"];
    expect(screen.getByRole("link", { name: "Edit" })).toBeTruthy();
    for (const name of names) expect(screen.getByRole("button", { name })).toBeTruthy();

    changeRole(store, "viewer");
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();
    for (const name of [...names, "Send to author"]) {
      expect(screen.queryByRole("button", { name })).toBeNull();
    }

    const stop = screen.getByRole("button", { name: "Stop" });
    expect(stop.getAttribute("aria-disabled")).toBeNull();
    fireEvent.click(stop);
    await acknowledgeStop(socket);
    act(() => store.set(stoppingAtom, true));
    expect(stop.getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByText("The planner is restarting")).toBeTruthy();
  } finally {
    offSuggestion();
    offOffer();
  }
});

it("test_viewers_do_not_see_the_locked_edit_control", () => {
  const store = setup("owner");
  const locked = { ...doc, lock: { reason: "done" as const, notice: "Done", plan: null } };
  render(
    <Provider store={store}>
      <MemoryRouter>
        <HeadingActions doc={locked} pressureActive={false} />
      </MemoryRouter>
    </Provider>,
  );
  expect(screen.getByRole("button", { name: "Edit" }).getAttribute("aria-disabled")).toBe("true");
  changeRole(store, "viewer");
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
});

it("test_settle_and_triage_controls_disappear_at_their_respective_role_thresholds", () => {
  const store = setup("owner");
  const view = {
    ...trace,
    documents: trace.documents.map((entry) =>
      entry.path === path
        ? { ...entry, settle: "draft" as const, progress: "written" as const }
        : entry,
    ),
  };
  store.set(traceAtom("demo"), { trace: view, error: null });
  vi.stubGlobal("fetch", () => new Promise(() => {}));
  const context = {
    trace: view,
    feature: "demo",
    entry: view.findings[0]!,
    ledger: { hash: "sha256:ledger", problem: null },
    addressing: false,
  };
  render(
    <Provider store={store}>
      <MemoryRouter>
        <SettleControl feature="demo" path={path} hash={doc.hash} />
        <SettleAllButton feature="demo" role="section" />
        <Actions {...context} onDismissed={vi.fn()} />
        <Reopen {...context} onReopened={vi.fn()} />
      </MemoryRouter>
    </Provider>,
  );
  expect(screen.getByRole("button", { name: "Mark settled" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Settle all specs" })).toBeTruthy();
  changeRole(store, "editor");
  expect(screen.queryByRole("button", { name: /settle/i })).toBeNull();
  expect(screen.getByRole("button", { name: /^Reopen/ })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: /^Dismiss/ }));
  expect(screen.getByRole("textbox", { name: "Reason for dismissing" })).toBeTruthy();

  changeRole(store, "commenter");
  expect(screen.queryByRole("textbox", { name: "Reason for dismissing" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Reopen/ })).toBeNull();
  changeRole(store, "editor");
  expect(screen.getByRole("button", { name: /^Dismiss/ })).toBeTruthy();
});
