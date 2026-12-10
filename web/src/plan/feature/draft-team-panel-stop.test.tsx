import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import { roomSnapshotSchema } from "@/plan/api/schema-rooms";
import { installChatSubscription, snapshotAtom } from "@/plan/chat/model";
import { roomSnapshotAtom } from "@/plan/chat/room-model";
import { authoringAtom, draftTeamAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { paths, renderPanel, server, session, storeFor } from "./draft-team-panel-kit";

/** The room a draft team runs in. */
const teamRoom = roomSnapshotSchema.parse({
  chat: {
    id: "team-room",
    feature: "feature",
    name: "Draft all sections",
    offer: "draft-all-sections",
    state: "working",
    people: [],
    started_by: { id: "local", display_name: "You" },
    started_at: session.started_at,
    last_message_at: null,
    last_message: null,
    ended_by: null,
    ended_at: null,
  },
  messages: [],
  turns: [],
  queue: [],
  prompts: [],
  returned: [],
});

function installSocket(store: ReturnType<typeof createStore>) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  /** The room's own session, as its turn frames name it. */
  const roomSession = (chat: string) =>
    fake.receive({
      type: "chat",
      frame: "room",
      room: "turn",
      chat,
      delta: { op: "session", session },
    });
  const reply = (error: string | null = null) => {
    const request = fake.sent.at(-1);
    if (request?.type !== "chat") throw new Error("Expected a chat command");
    fake.receive({
      type: "chat",
      frame: "result",
      client_id: request.client_id,
      ok: error === null,
      error,
    });
  };
  return { send: fake.send, reply, roomSession };
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("DraftTeamPanel", () => {
  it("confirms before sending the end command and prevents duplicate stops", async () => {
    const store = storeFor();
    const socket = installSocket(store);
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    renderPanel(store);

    const button = screen.getByRole("button", { name: "Stop the team" });
    fireEvent.click(button);
    fireEvent.click(button);

    expect(confirm).toHaveBeenCalledExactlyOnceWith(
      "Stop the team? Documents already written stay.",
    );
    expect(socket.send).toHaveBeenCalledExactlyOnceWith({
      type: "chat",
      command: "end",
      session: session.id,
      client_id: expect.any(String),
    });
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByText("Stopping the team")).toBeTruthy();
    await act(async () => socket.reply());
    expect(button.getAttribute("aria-disabled")).toBeNull();
    expect(store.get(draftTeamAtom)?.documents).toEqual(paths);
  });

  it("does not send when confirmation is declined", () => {
    const store = storeFor();
    const socket = installSocket(store);
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    renderPanel(store);

    fireEvent.click(screen.getByRole("button", { name: "Stop the team" }));

    expect(confirm).toHaveBeenCalledExactlyOnceWith(
      "Stop the team? Documents already written stay.",
    );
    expect(socket.send).not.toHaveBeenCalled();
  });

  it("does not end another session that becomes current during confirmation", () => {
    const store = storeFor();
    const socket = installSocket(store);
    vi.spyOn(window, "confirm").mockImplementation(() => {
      store.set(snapshotAtom, {
        ...store.get(snapshotAtom),
        session: { ...session, id: "vision" },
      });
      return true;
    });
    renderPanel(store);

    fireEvent.click(screen.getByRole("button", { name: "Stop the team" }));

    expect(socket.send).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Stop the team" })).toBeNull();
  });

  it("shows the read-only reason and a stop button that cannot send", () => {
    const store = storeFor();
    store.set(serverInfoAtom, server);
    const socket = installSocket(store);
    const confirm = vi.spyOn(window, "confirm");
    renderPanel(store);

    const button = screen.getByRole("button", { name: "Stop the team" });
    expect(screen.getAllByRole("button")).toHaveLength(1);
    fireEvent.click(button);

    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByText("Stopping the team requires authoring")).toBeTruthy();
    expect(screen.getByText("Read-only")).toBeTruthy();
    expect(confirm).not.toHaveBeenCalled();
    expect(socket.send).not.toHaveBeenCalled();
  });

  it("renders the other author name through Untrusted in the blocked reason", () => {
    const store = storeFor();
    store.set(authoringAtom, {
      holder: { ...hello.you, name: "Other\u202Eauthor", away_since: null, frees_at: null },
    });
    renderPanel(store);

    expect(screen.getByText("Other⟨U+202E⟩author holds authoring")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Stop the team" }).getAttribute("aria-disabled"),
    ).toBe("true");
  });

  it("ends a draft team's room by its chat, naming no session", () => {
    const store = storeFor();
    const socket = installSocket(store);
    const uninstall = installChatSubscription(store);
    store.set(roomSnapshotAtom, teamRoom);
    socket.roomSession("team-room");
    socket.send.mockClear();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderPanel(store);

    fireEvent.click(screen.getByRole("button", { name: "Stop the team" }));

    expect(socket.send).toHaveBeenCalledExactlyOnceWith({
      type: "chat",
      command: "end",
      chat: "team-room",
      client_id: expect.any(String),
    });
    uninstall();
  });

  it("shows a refused stop as visible text and allows retrying", async () => {
    const store = storeFor();
    const socket = installSocket(store);
    vi.spyOn(window, "confirm").mockReturnValue(true);
    renderPanel(store);

    const button = screen.getByRole("button", { name: "Stop the team" });
    fireEvent.click(button);
    await act(async () => socket.reply("Stop\u202Erefused"));

    expect(screen.getByRole("alert").textContent).toBe("Stop⟨U+202E⟩refused");
    expect(button.getAttribute("aria-disabled")).toBeNull();
  });
});
