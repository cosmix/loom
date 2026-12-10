import { createStore } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import type { InboxSummary } from "@/plan/api/schema-inbox";
import { applyInboxMessageAtom } from "@/plan/inbox/state";
import { followTargetAtom } from "@/plan/live/presence-atoms";
import { connectionEpochAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { mentionNoticeAtom } from "./chat-mentions";
import { draftAtom } from "./drafts";
import { watchChatMentions } from "./mention-arrival";
import { snapshotAtom } from "./model";
import { roomDraftsAtom } from "./room-drafts";
import { selectRoomAtom } from "./room-model";
import { roomLobbyAtom, roomViewAtom } from "./room-panel-state";
import { screenAtom } from "./screen";
import { chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "./sheet-state";

let serial = 0;

function desktop(matches: boolean) {
  vi.spyOn(window, "matchMedia").mockImplementation(
    (query) => ({ matches: query === DESKTOP && matches, media: query }) as MediaQueryList,
  );
}

function entry(chat: string, count: number, authors = ["Dana", "Bo"]) {
  return {
    feature: "alpha",
    chat,
    title: `Chat ${chat}`,
    count,
    authors,
    at: "2026-12-05T10:00:00+00:00",
  };
}

type Mentions = InboxSummary["chat_mentions"];

/** A hosted tab on the alpha feature with the panel open and idle, watching the summaries. */
function seat() {
  const store = createStore();
  store.set(serverInfoAtom, {
    ...hello.server,
    project_key: `arrival-${++serial}`,
    read_only: [],
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(screenAtom, { feature: "alpha", plan: null });
  const stop = watchChatMentions(store);
  const summary = (chat_mentions: Mentions) =>
    store.set(applyInboxMessageAtom, {
      type: "inbox",
      event: "summary",
      unread: 0,
      waiting: [],
      per_feature: [],
      chat_mentions,
    });
  return { store, summary, stop };
}

/** A tab the person is looking at: visible, and the window that has focus. */
function looking(visible: boolean, focused: boolean) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => (visible ? "visible" : "hidden"),
  });
  vi.spyOn(document, "hasFocus").mockReturnValue(focused);
}

beforeEach(() => {
  desktop(true);
  looking(true, true);
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(document, "visibilityState");
});

describe("a mention that arrives while the panel is idle", () => {
  it("opens the chat when its count grew", () => {
    const { store, summary } = seat();
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    summary([entry("c1", 2)]);
    expect(store.get(selectRoomAtom)).toBe("c1");
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });

  it("opens the chat of a new entry", () => {
    const { store, summary } = seat();
    summary([]);
    summary([entry("c2", 1)]);
    expect(store.get(selectRoomAtom)).toBe("c2");
  });

  it("opens the sheet's chat on a narrow screen when the sheet is open", () => {
    desktop(false);
    const { store, summary } = seat();
    store.set(chatSheetOpenAtom, true);
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBe("c1");
  });

  it("does nothing when the count stays or falls", () => {
    const { store, summary } = seat();
    summary([entry("c1", 2), entry("c2", 3)]);
    summary([entry("c1", 2), entry("c2", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });
});

describe("a mention that must not take the panel", () => {
  it("raises the notice, naming the newest author, and selects nothing", () => {
    const { store, summary } = seat();
    store.set(chatCollapsedAtom, true);
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)).toEqual({
      feature: "alpha",
      chat: "c1",
      title: "Chat c1",
      by: "Bo",
    });
  });

  it("raises the notice on a narrow screen with the sheet shut", () => {
    desktop(false);
    const { store, summary } = seat();
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("keeps a typed new-chat draft", () => {
    const { store, summary } = seat();
    store.set(roomDraftsAtom, { feature: "alpha", chat: null }, (draft) => ({
      ...draft,
      text: "half a thought",
    }));
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("keeps a new chat that holds only an attachment", () => {
    const { store, summary } = seat();
    store.set(roomDraftsAtom, { feature: "alpha", chat: null }, (draft) => ({
      ...draft,
      attachments: [{ kind: "file", id: "f1", name: "a.txt", media_type: "text/plain", bytes: 1 }],
    }));
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("keeps a session composer's attachment", () => {
    const { store, summary } = seat();
    store.set(draftAtom, {
      text: "",
      attachments: [{ kind: "file", id: "f1", name: "a.txt", media_type: "text/plain", bytes: 1 }],
    });
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("leaves another chat the person has open", () => {
    const { store, summary } = seat();
    store.set(selectRoomAtom, "other");
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBe("other");
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("keeps the new chat the reader just opened: an empty box is not idle", () => {
    const { store, summary } = seat();
    // An open planner: the reader may start a chat on a feature the project lists.
    store.set(serverInfoAtom, {
      ...store.get(serverInfoAtom)!,
      hosted: { open: true, may_create: true, needs_nickname: false, email_identifies: true },
    });
    const [checklist] = hello.checklists.map((item) => checklistViewSchema.parse(item));
    store.set(projectAtom, {
      checklists: [{ ...checklist!, feature: "alpha" }],
      standalone: [],
      moves: [],
    });
    store.set(roomLobbyAtom, "new");
    expect(store.get(roomViewAtom)).toBe("new");
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(roomViewAtom)).toBe("new");
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it.each(["idle", "ended"] as const)("keeps a %s solo session the panel shows", (state) => {
    const { store, summary } = seat();
    const snapshot = chatSnapshotSchema.parse(snapshotFixture);
    store.set(snapshotAtom, {
      ...snapshot,
      session: { ...snapshot.session!, state },
    });
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("raises the notice in a hidden tab, so the mention stays unread", () => {
    const { store, summary } = seat();
    looking(false, true);
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("raises the notice in a window that has lost focus", () => {
    const { store, summary } = seat();
    looking(true, false);
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("raises no notice behind the open sheet of a narrow screen", () => {
    desktop(false);
    const { store, summary } = seat();
    store.set(chatSheetOpenAtom, true);
    store.set(selectRoomAtom, "other");
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBe("other");
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });

  it("raises the notice on another feature's page", () => {
    const { store, summary } = seat();
    store.set(screenAtom, { feature: "beta", plan: null });
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.feature).toBe("alpha");
  });

  it("raises the notice while following someone", () => {
    const { store, summary } = seat();
    store.set(followTargetAtom, "person-1");
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)?.chat).toBe("c1");
  });

  it("does nothing for the chat that is already open", () => {
    const { store, summary } = seat();
    store.set(selectRoomAtom, "c1");
    summary([]);
    summary([entry("c1", 1)]);
    expect(store.get(selectRoomAtom)).toBe("c1");
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });
});

describe("the first summary of a connection", () => {
  it("fills the rows and reacts to nothing", () => {
    const { store, summary } = seat();
    summary([entry("c1", 3)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });

  it("is the first again after a reconnect", () => {
    const { store, summary } = seat();
    summary([entry("c1", 1)]);
    store.set(connectionEpochAtom, 1);
    summary([entry("c1", 4)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)).toBeNull();
    summary([entry("c1", 5)]);
    expect(store.get(selectRoomAtom)).toBe("c1");
  });

  it("is the first again once the watch has stopped and started", () => {
    const { store, summary, stop } = seat();
    summary([entry("c1", 1)]);
    stop();
    watchChatMentions(store);
    summary([entry("c1", 2)]);
    expect(store.get(selectRoomAtom)).toBeNull();
    expect(store.get(mentionNoticeAtom)).toBeNull();
  });
});
