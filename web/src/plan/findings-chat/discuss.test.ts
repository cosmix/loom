import { createStore } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import chatFixture from "@/plan/api/fixtures/chat-snapshot.json";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import { pendingAttachmentsAtom } from "@/plan/attachments/atoms";
import type { FileDraft, FindingsDraft } from "@/plan/attachments/types";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { ATTACHMENT_LIMIT_NOTE, draftAtom, MAX_ATTACHMENTS } from "@/plan/chat/drafts";
import { snapshotAtom } from "@/plan/chat/model";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { roomDraft, roomDraftsAtom } from "@/plan/chat/room-drafts";
import { screenAtom } from "@/plan/chat/screen";
import { chatSheetOpenAtom, DESKTOP } from "@/plan/chat/sheet-state";
import { serverInfoAtom } from "@/plan/state/atoms";

import { discussFindings, PLAN_A_FIX_TEXT, scopeLabel, type FindingsScope } from "./discuss";

const scope: FindingsScope = {
  feature: "atlas",
  ids: ["F-1", "F-2"],
  group: "G-1",
  label: "G-1 · 2 findings",
};
const chip = { kind: "findings", ...scope };
const files = (count: number): FileDraft[] =>
  Array.from({ length: count }, (_, n) => ({
    kind: "file",
    id: `f${n}`,
    name: `notes-${n}.txt`,
    media_type: "text/plain",
    bytes: 1,
  }));
const server = {
  project: "p",
  port: 1,
  remote: false,
  stopping: false,
  read_only: [],
  you: { public_id: "me", name: "Me" },
};
let project = 0;
const posted = vi.fn();

function setup() {
  const store = createStore();
  store.set(serverInfoAtom, { ...server, project_key: `discuss-${++project}` });
  return store;
}

/** A chat open on feature `beta` while the screen belongs to no feature. */
function openElsewhere(store: ReturnType<typeof createStore>) {
  const snapshot = chatSnapshotSchema.parse(chatFixture);
  const session = { ...snapshot.session!, state: "idle" as const, feature: "beta", plan: null };
  store.set(snapshotAtom, { ...snapshot, session });
  store.set(screenAtom, { feature: null, plan: null });
}

beforeEach(() => {
  localStorage.clear();
  posted.mockClear();
  vi.stubGlobal("fetch", posted);
});
afterEach(() => vi.unstubAllGlobals());

describe("scopeLabel", () => {
  it("names a group with its count, one finding by id and a selection by count", () => {
    expect(scopeLabel(["F-1", "F-2"], "G-3")).toBe("G-3 · 2 findings");
    expect(scopeLabel(["F-1"], "G-3")).toBe("G-3 · 1 finding");
    expect(scopeLabel(["F-12"], null)).toBe("F-12");
    expect(scopeLabel(["F-1", "F-2", "F-3"], null)).toBe("3 findings");
  });
});

describe("discussFindings", () => {
  it("opens the chat with one chip and the composer focused, sending nothing", () => {
    const store = setup();
    store.set(offerErrorAtom, "an earlier refusal");
    discussFindings(store, scope);
    expect(store.get(pendingAttachmentsAtom)).toEqual([chip]);
    expect(store.get(draftAtom).text).toBe("");
    expect(store.get(offerErrorAtom)).toBeNull();
    expect(store.get(focusComposerAtom)).toBe(true);
    // The chat is revealed: where the panel does not dock, its sheet opens.
    expect(store.get(chatSheetOpenAtom)).toBe(!window.matchMedia(DESKTOP).matches);
    expect(posted).not.toHaveBeenCalled();
  });

  it("adds no second chip for the same scope, pending or only saved", () => {
    const store = setup();
    discussFindings(store, scope);
    discussFindings(store, { ...scope, ids: ["F-2", "F-1"] });
    expect(store.get(pendingAttachmentsAtom)).toEqual([chip]);

    const reloaded = setup();
    reloaded.set(draftAtom, {
      text: "",
      attachments: [{ ...scope, kind: "findings", ids: ["F-2", "F-1"] }],
    });
    discussFindings(reloaded, scope);
    expect(reloaded.get(pendingAttachmentsAtom)).toEqual([]);
    expect(reloaded.get(offerErrorAtom)).toBeNull();
  });

  it("refuses a full message and touches nothing", () => {
    const store = setup();
    const saved = { text: "", attachments: files(MAX_ATTACHMENTS) };
    store.set(draftAtom, saved);
    discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT });
    expect(store.get(pendingAttachmentsAtom)).toEqual([]);
    expect(store.get(draftAtom)).toEqual(saved);
    expect(store.get(offerErrorAtom)).toBe(ATTACHMENT_LIMIT_NOTE);
    expect(store.get(focusComposerAtom)).toBe(false);
  });

  it("counts saved and pending chips together", () => {
    const store = setup();
    const all = files(MAX_ATTACHMENTS);
    store.set(draftAtom, { text: "", attachments: all.slice(0, 4) });
    store.set(pendingAttachmentsAtom, all.slice(4));
    discussFindings(store, scope);
    expect(store.get(pendingAttachmentsAtom)).toEqual(all.slice(4));
    expect(store.get(offerErrorAtom)).toBe(ATTACHMENT_LIMIT_NOTE);
  });

  it("takes a full message that already holds the scope", () => {
    const store = setup();
    const own: FindingsDraft = { ...scope, kind: "findings", ids: [...scope.ids] };
    const held = [...files(MAX_ATTACHMENTS - 1), own];
    store.set(pendingAttachmentsAtom, held);
    discussFindings(store, scope);
    expect(store.get(pendingAttachmentsAtom)).toEqual(held);
    expect(store.get(offerErrorAtom)).toBeNull();
    expect(store.get(focusComposerAtom)).toBe(true);
  });

  it("refuses while the open chat is on another screen", () => {
    const store = setup();
    openElsewhere(store);
    discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT });
    expect(store.get(pendingAttachmentsAtom)).toEqual([]);
    expect(store.get(draftAtom).text).toBe("");
    expect(store.get(offerErrorAtom)).toMatch(/^Finish the session in .+ first\.$/);
    expect(store.get(focusComposerAtom)).toBe(false);
  });

  it("prefills an empty box and never overwrites typed words", () => {
    const store = setup();
    discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT });
    expect(store.get(draftAtom).text).toBe(PLAN_A_FIX_TEXT);
    store.set(draftAtom, (draft) => ({ ...draft, text: "My own words" }));
    discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT });
    expect(store.get(draftAtom).text).toBe("My own words");
  });

  it("prefills the box of a new hosted chat, which keeps its own words", () => {
    const store = setup();
    store.set(serverInfoAtom, {
      ...server,
      project_key: `discuss-${project}`,
      hosted: { open: true, may_create: true, needs_nickname: false, email_identifies: false },
    });
    store.set(screenAtom, { feature: "atlas", plan: null });
    discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT });
    const target = { feature: "atlas", chat: null };
    expect(roomDraft(store.get(roomDraftsAtom), target).text).toBe(PLAN_A_FIX_TEXT);
    expect(store.get(draftAtom).text).toBe("");
    expect(roomDraft(store.get(roomDraftsAtom), target).attachments).toEqual([chip]);
  });
});
