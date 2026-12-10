import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Attachment, Item } from "@/plan/api/schema-chat";
import type { FindingsDraft } from "@/plan/attachments/types";
import { connectionAtom } from "@/plan/state/atoms";
import { SentChips } from "./chips";
import { ComposerArea } from "./composer";
import { initial, installComposerLifecycle, mount, send, setup, type } from "./composer-harness";
import { draftAtom } from "./drafts";
import { unconfirmedSendsAtom } from "./model";
import { Transcript } from "./transcript";
import { sessionSnapshotFrame } from "./session-frames-kit";

installComposerLifecycle();
beforeEach(() => {
  vi.stubGlobal(
    "fetch",
    vi.fn(() => new Promise<Response>(() => {})),
  );
});

const chip: FindingsDraft = {
  kind: "findings",
  feature: "atlas",
  ids: ["F-1", "F-2"],
  group: "G-1",
  label: "G-1 · 2 findings",
};
const input = { ...chip };

/** The chip as the server delivers it: the ledger's path and the findings' text added. */
const delivered: Attachment = {
  kind: "findings",
  path: "doc/atlas/findings.md",
  anchor: null,
  lines: null,
  stage: null,
  summary_sentence: null,
  rests_on: [],
  quote: "F-1 The first finding\nF-2 The second finding",
  changed_since_selected: false,
  locked: null,
  findings: { feature: "atlas", ids: ["F-1", "F-2"], group: "G-1", label: "G-1 · 2 findings" },
};

type Harness = ReturnType<typeof setup>;

const echo = (fields: Partial<Extract<Item, { type: "user" }>>): Item => ({
  type: "user",
  id: "echo",
  text: "Look at these",
  attachments: [delivered],
  delivery: "delivered",
  origin: null,
  command: null,
  ...fields,
});

function snapshot(h: Harness, items: Item[]) {
  act(() =>
    h.receive(
      "chat",
      sessionSnapshotFrame({
        session: { ...initial.session!, state: "working" },
        turns: [{ ...initial.turns[0], open: true, items }],
        queue: [],
        previous: null,
      }),
    ),
  );
}

async function sendDraft(h: Harness) {
  act(() => h.store.set(draftAtom, { text: "", attachments: [chip] }));
  type("Look at these");
  await act(async () => {
    fireEvent.click(send());
  });
}

describe("a findings chip in a solo chat", () => {
  it("shows its label with a remove and nothing to open", () => {
    const h = setup("idle");
    mount(h.store);
    act(() => h.store.set(draftAtom, { text: "", attachments: [chip] }));
    const chips = screen.getByRole("group", { name: "Pending attachments" });
    expect(within(chips).getByText("G-1 · 2 findings")).toBeTruthy();
    expect(within(chips).queryByRole("button", { name: "G-1 · 2 findings" })).toBeNull();
    fireEvent.click(within(chips).getByRole("button", { name: "Remove G-1 · 2 findings" }));
    expect(h.store.get(draftAtom).attachments).toEqual([]);
  });

  it.each([
    ["send", "idle" as const],
    ["start", null],
  ])("goes out in the %s command as a findings input", async (command, state) => {
    const h = setup(state);
    mount(h.store);
    await sendDraft(h);
    expect(h.sent).toHaveLength(1);
    expect(h.sent[0]).toMatchObject({ command, text: "Look at these" });
    expect(h.sent[0].attachments).toEqual([input]);
    await h.result();
    expect(h.store.get(draftAtom).attachments).toEqual([]);
  });

  it("is confirmed by the delivered item that carries the ledger's text", async () => {
    const h = setup("working");
    mount(h.store);
    await sendDraft(h);
    act(() => h.store.set(connectionAtom, { ...open, phase: "reconnecting" }));
    await act(async () => {});
    expect(h.store.get(unconfirmedSendsAtom)).toHaveLength(1);
    act(() => h.store.set(connectionAtom, open));
    snapshot(h, [echo({})]);
    expect(h.store.get(unconfirmedSendsAtom)).toEqual([]);
  });

  it("keeps its scope when an undelivered message is resent", async () => {
    const h = setup("working");
    mount(
      h.store,
      <>
        <Transcript />
        <ComposerArea />
      </>,
    );
    snapshot(h, [echo({ delivery: "undelivered" })]);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Resend" }));
    });
    expect(h.sent).toHaveLength(1);
    expect(h.sent[0].attachments).toEqual([input]);
  });

  it("reads as its label once sent, with no document status", async () => {
    const h = setup("idle");
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response(JSON.stringify({ turn: initial.turns[0].id, files: [] }))),
    );
    const item = echo({}) as Extract<Item, { type: "user" }>;
    mount(h.store, <SentChips item={item} turn={{ ...initial.turns[0], open: false }} />);
    await act(async () => {});
    const chips = screen.getByRole("group", { name: "Sent attachments" });
    expect(within(chips).getByText("G-1 · 2 findings")).toBeTruthy();
    expect(within(chips).queryByRole("button")).toBeNull();
    expect(within(chips).queryByText("unchanged")).toBeNull();
  });
});

const open = { phase: "open" as const, everOpen: true, lastMessageAt: null };
