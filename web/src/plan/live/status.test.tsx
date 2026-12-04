import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { atom, createStore } from "jotai/vanilla";
import * as encoding from "lib0/encoding";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it } from "vitest";
import { writeSyncStep2 } from "y-protocols/sync";
import { Doc } from "yjs";

import { TooltipProvider } from "@/components/ui/tooltip";
import docFixture from "@/plan/api/fixtures/files-doc-plan.json";
import { docViewSchema } from "@/plan/api/schema-files";
import { EditMode } from "@/plan/editor/edit-mode";
import { docRel } from "@/plan/files/address";
import { validationAtom } from "@/plan/files/atoms";
import { connectionAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import type { OfflineRecovery } from "./offline-return";
import { openLiveDoc } from "./provider";
import { LiveWriteStatus } from "./status";

const doc = docViewSchema.parse(docFixture);
const path = docRel(doc.path);
afterEach(cleanup);

it("announces stable writing states and describes disk failures", () => {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(connectionAtom, (state) => ({ ...state, phase: "open" }));
  const live = openLiveDoc(store, path);
  try {
    render(
      <Provider store={store}>
        <LiveWriteStatus handle={live} />
      </Provider>,
    );
    screen.getByRole("group", { name: "Saved" }).focus();
    expect(document.activeElement).toBe(screen.getByRole("group", { name: "Saved" }));

    socket.receive({ type: "live_writing", event: "status", path, status: "saving" });
    expect(screen.getByRole("group", { name: "Saving…" })).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe("");
    socket.receive({
      type: "live_writing",
      event: "status",
      path,
      status: "cant_write",
      reason: "Disk full",
    });
    expect(
      screen.getByRole("group", { name: "Can't write to disk" }).getAttribute("aria-description"),
    ).toBe("Disk full");
    expect(screen.getByRole("status").textContent).toBe("Can't write to disk");

    act(() => store.set(connectionAtom, (state) => ({ ...state, phase: "reconnecting" })));
    expect(screen.getByRole("status").textContent).toBe("Offline — edits kept in this browser");
    act(() => store.set(connectionAtom, (state) => ({ ...state, phase: "open" })));
    socket.receive({ type: "live_writing", event: "status", path, status: "saved" });
    expect(screen.getByRole("status").textContent).toBe("Saved");
  } finally {
    live.close();
  }
});

it("updates the offline label when draft storage falls back to memory", () => {
  const store = createStore();
  store.set(planSocketAtom, fakePlanSocket().socket);
  const live = openLiveDoc(store, path);
  const persistent = atom(true);
  const offline = {
    persistent,
    result: atom(null) as OfflineRecovery["result"],
    mayHaveDraft: () => false,
    takeOverlaps: () => [],
    async recover() {
      return true;
    },
  };
  try {
    render(
      <Provider store={store}>
        <LiveWriteStatus handle={{ status: live.status, offline }} />
      </Provider>,
    );
    act(() => store.set(persistent, false));
    expect(
      screen.getByRole("group", {
        name: "Offline — edits kept in this browser (not kept across reloads)",
      }),
    ).toBeTruthy();
  } finally {
    live.close();
  }
});

function renderHostedEditor() {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(serverInfoAtom, {
    project: "example",
    project_key: "example",
    port: 7272,
    remote: false,
    read_only: [],
    stopping: false,
    you: { public_id: "ada", name: "Ada" },
    hosted: { open: true, may_create: true, needs_nickname: false, email_identifies: false },
  });
  store.set(connectionAtom, (state) => ({ ...state, phase: "open" }));
  render(
    <Provider store={store}>
      <MemoryRouter>
        <TooltipProvider>
          <EditMode doc={doc} />
        </TooltipProvider>
      </MemoryRouter>
    </Provider>,
  );
  const server = new Doc();
  server.getText("text").insert(0, "Text from the shared document");
  socket.receive({
    type: "live",
    event: "opened",
    path,
    channel: 1,
    incarnation: "test",
    editable: true,
  });
  const encoder = encoding.createEncoder();
  writeSyncStep2(encoder, server);
  server.destroy();
  socket.receiveBinary(
    encodeFrame(FrameKind.Sync, 1, encoding.toUint8Array(encoder)).slice().buffer,
  );
  return { store, socket };
}

it("routes hosted save shortcuts to write_now while validation errors remain", async () => {
  const { store, socket } = renderHostedEditor();
  const source = await screen.findByLabelText("Document source");
  act(() =>
    store.set(validationAtom, {
      [doc.path]: {
        ...doc.plan!.validation!,
        valid: false,
        errors: [{ line: 1, column: null, stage_id: null, message: "Invalid step" }],
      },
    }),
  );
  expect(screen.getByText("This plan has validation errors (1)")).toBeTruthy();
  expect(fireEvent.keyDown(source, { key: "s", ctrlKey: true })).toBe(false);
  expect(fireEvent.keyDown(source, { key: "s", metaKey: true })).toBe(false);
  expect(socket.sent.slice(-2)).toEqual([
    { type: "live_writing", command: "write_now", path },
    { type: "live_writing", command: "write_now", path },
  ]);
  expect(screen.queryByRole("button", { name: /^save/i })).toBeNull();
  socket.receive({ type: "live_writing", event: "notice", path, notice: { kind: "removed" } });
  expect(source.getAttribute("contenteditable")).toBe("false");
  fireEvent.keyDown(source, { key: "s", ctrlKey: true });
  expect(socket.sent.filter((message) => message.type === "live_writing")).toHaveLength(2);
});
