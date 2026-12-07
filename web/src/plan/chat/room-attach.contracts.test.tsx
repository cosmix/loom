import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, beforeEach, expect, it, vi } from "vitest";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { ChatPanel } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomSnapshotAtom } from "./room-model";

beforeAll(async () => {
  await import("./room-content");
});

const at = "2026-12-03T09:00:00Z";
const dana = { id: "dana", display_name: "Dana", email: "dana@example.test" };
const priya = { id: "priya", display_name: "Priya", email: "priya@example.test" };
const room: RoomSnapshot = {
  chat: {
    id: "room",
    feature: "demo",
    name: "Section 5",
    offer: null,
    state: "working",
    people: [dana, priya],
    started_by: dana,
    started_at: at,
    last_message_at: at,
    last_message: null,
    ended_by: null,
    ended_at: null,
  },
  messages: [],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
};
const stored = { id: "f1", name: "notes.txt", media_type: "text/plain", bytes: 5 };

installPanelLifecycle();

beforeEach(() => {
  vi.stubGlobal(
    "URL",
    Object.assign(URL, { createObjectURL: () => "blob:x", revokeObjectURL: () => {} }),
  );
});

/** POST /api/attachments answers `stored`; any other request answers an empty people list. */
function answerFetch() {
  const fetchMock = vi.fn<typeof fetch>(async (input) =>
    String(input).startsWith("/api/attachments")
      ? Response.json(stored)
      : Response.json({ people: [] }),
  );
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

async function mount() {
  const store = storeFor();
  const server = store.get(serverInfoAtom);
  if (!server) throw new Error("Missing test server info");
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(youAtom, { public_id: dana.id, name: dana.display_name, person: dana });
  store.set(roleFeatureAtom, "demo");
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  store.set(roomSnapshotAtom, room);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const panel = within(screen.getByRole("complementary", { name: "Chat" }));
  const box = await panel.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  return { fake, panel, box };
}

it("room_composer_sends_dropped_file", async () => {
  const fetchMock = answerFetch();
  const { fake, panel, box } = await mount();
  const file = new File(["hello"], "notes.txt", { type: "text/plain" });
  const dataTransfer = { files: [file], types: ["Files"] };
  fireEvent.dragOver(box, { dataTransfer });
  fireEvent.drop(box, { dataTransfer });
  await waitFor(() =>
    expect(fetchMock.mock.calls.some(([url]) => String(url).startsWith("/api/attachments"))).toBe(
      true,
    ),
  );
  // Let the upload answer settle into the draft before sending.
  await act(async () => {
    for (let tick = 0; tick < 5; tick += 1) await new Promise((done) => setTimeout(done, 0));
  });
  fireEvent.change(box, { target: { value: "hello" } });
  // Dana is alone in this chat, so Send reads "Ask Claude".
  fireEvent.click(panel.getByRole("button", { name: /^(?:Send|Ask Claude)$/ }));
  await waitFor(() => {
    const posts = fake.sent.filter(
      (message) => message.type === "chat" && message.command === "post",
    );
    expect(posts).toContainEqual(
      expect.objectContaining({
        attachments: expect.arrayContaining([
          expect.objectContaining({ kind: "file", id: "f1", name: "notes.txt" }),
        ]),
      }),
    );
  });
});

it("room_composer_offers_upload", async () => {
  answerFetch();
  const { panel, box } = await mount();
  expect(box.getAttribute("placeholder")?.trim()).toBeTruthy();
  const attach = panel.getByRole("button", { name: /Attach/ });
  // A menu button may open on pointer down (a menu primitive) or on click (a plain button).
  fireEvent.pointerDown(attach, { button: 0, ctrlKey: false });
  if (!screen.queryByRole("menu")) fireEvent.click(attach);
  expect(await screen.findByRole("menuitem", { name: "Upload from your computer" })).toBeTruthy();
  expect(screen.getByRole("menuitem", { name: "Attach a project document" })).toBeTruthy();
});
