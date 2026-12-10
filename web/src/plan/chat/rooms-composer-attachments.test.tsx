import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import { fileTreeSchema } from "@/plan/api/schema-files";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { treeAtom } from "@/plan/files/atoms";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom, stoppingAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { roomDraft, roomDraftsAtom } from "./room-drafts";
import { ChatPanel } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomSnapshotAtom } from "./room-model";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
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
  // Priya has written here, so Dana's untagged words are talk between people.
  messages: [
    {
      chat: "room",
      id: "hello",
      seq: 1,
      author: priya,
      text: "Morning",
      attachments: [],
      to_claude: false,
      note: null,
      state: "posted",
      turn: null,
      at,
    },
  ],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
};

installPanelLifecycle();

/** The attachments of the open chat's draft: what its next post carries. */
const drafted = (store: ReturnType<typeof storeFor>) =>
  roomDraft(store.get(roomDraftsAtom), { feature: "demo", chat: "room" }).attachments;

/** Dana, an editor of demo, on a hosted server. */
function hostedStore() {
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
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  return { store, fake };
}

async function openPanel(store: ReturnType<typeof storeFor>) {
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const panel = within(screen.getByRole("complementary", { name: "Chat" }));
  // The room's composer is a lazy chunk, so it arrives after the first render.
  const box = await panel.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  return { panel, box };
}

async function mount(snapshot = room) {
  const { store, fake } = hostedStore();
  store.set(roomSnapshotAtom, snapshot);
  return { store, fake, ...(await openPanel(store)) };
}

const NOTE = "Everyone in this chat can open the files you attach";
const upload = { id: "f1", name: "notes.txt", media_type: "text/plain", bytes: 5 };

function openAttachMenu(panel: Awaited<ReturnType<typeof mount>>["panel"]) {
  fireEvent.pointerDown(panel.getByRole("button", { name: "Attach" }), {
    button: 0,
    ctrlKey: false,
  });
}

it("uploads the files picked from this computer and says the chat can open them", async () => {
  const fetchMock = vi.fn<typeof fetch>(async (input) =>
    Response.json(String(input).startsWith("/api/attachments") ? upload : { people: [] }),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  expect(panel.queryByText(NOTE)).toBeNull();
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  const picker = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (!picker) throw new Error("Missing file input");
  const opened = vi.spyOn(picker, "click").mockImplementation(() => {});
  fireEvent.click(choice);
  expect(opened).toHaveBeenCalledTimes(1);
  expect(picker.accept).toContain("application/pdf");
  expect(picker.multiple).toBe(true);

  const file = new File(["hello"], "notes.txt", { type: "text/plain" });
  fireEvent.change(picker, { target: { files: [file] } });
  await waitFor(() => expect(drafted(store)).toEqual([{ kind: "file", ...upload }]));
  expect(String(fetchMock.mock.calls.at(-1)?.[0])).toBe("/api/attachments?name=notes.txt");
  const pending = within(panel.getByRole("group", { name: "Pending attachments" }));
  expect(pending.getByText("notes.txt")).toBeTruthy();
  expect(panel.getByText(NOTE)).toBeTruthy();
});

it("refuses a file over the upload limit before sending it", async () => {
  const fetchMock = vi.fn<typeof fetch>(async () => Response.json({ people: [] }));
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  const picker = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (!picker) throw new Error("Missing file input");
  const big = new File(["x"], "big.pdf", { type: "application/pdf" });
  Object.defineProperty(big, "size", { value: 10 * 1024 * 1024 + 1 });
  fireEvent.change(picker, { target: { files: [big] } });
  expect(await panel.findByText("big.pdf is over the 10 MiB limit.")).toBeTruthy();
  expect(drafted(store)).toEqual([]);
  expect(fetchMock.mock.calls.some(([url]) => String(url).startsWith("/api/attachments"))).toBe(
    false,
  );
});

it("attaches a project document picked from the searchable list", async () => {
  const fetchMock = vi.fn<typeof fetch>(async (input) =>
    Response.json(String(input).startsWith("/api/doc") ? docFixture : { people: [] }),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  act(() => store.set(treeAtom, fileTreeSchema.parse(treeFixture)));
  openAttachMenu(panel);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Attach a project document" }));

  const picker = within(await screen.findByRole("dialog", { name: "Attach a project document" }));
  const list = within(picker.getByRole("list", { name: "Project documents" }));
  expect(list.getAllByRole("button").length).toBeGreaterThan(1);
  const search = picker.getByRole("searchbox", { name: "Search project documents" });
  fireEvent.change(search, { target: { value: "no such document" } });
  expect(list.queryAllByRole("button")).toEqual([]);
  expect(picker.getByText("No document matches “no such document”.")).toBeTruthy();
  fireEvent.change(search, { target: { value: "notes" } });
  const [match] = list.getAllByRole("button");
  expect(list.getAllByRole("button")).toHaveLength(1);
  expect(match.textContent).toContain("doc/notes.md");

  fireEvent.click(match);
  await waitFor(() => expect(drafted(store)).toHaveLength(1));
  expect(String(fetchMock.mock.calls.at(-1)?.[0])).toContain("/api/doc?path=");
  expect(drafted(store)[0].kind).toBe("source");
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Attach a project document" })).toBeNull(),
  );
  // A document is no upload: nothing new is shared with the chat's people.
  expect(panel.queryByText(NOTE)).toBeNull();
});

it("drops a document still loading when the picker is closed, and adds no chip", async () => {
  let finish: (response: Response) => void = () => {};
  const slow = new Promise<Response>((resolve) => {
    finish = resolve;
  });
  const fetchMock = vi.fn<typeof fetch>((input) =>
    String(input).startsWith("/api/doc") ? slow : Promise.resolve(Response.json({ people: [] })),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  act(() => store.set(treeAtom, fileTreeSchema.parse(treeFixture)));
  openAttachMenu(panel);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Attach a project document" }));
  const picker = within(await screen.findByRole("dialog", { name: "Attach a project document" }));
  fireEvent.change(picker.getByRole("searchbox", { name: "Search project documents" }), {
    target: { value: "notes" },
  });
  fireEvent.click(
    within(picker.getByRole("list", { name: "Project documents" })).getAllByRole("button")[0],
  );
  await waitFor(() =>
    expect(fetchMock.mock.calls.some(([url]) => String(url).startsWith("/api/doc"))).toBe(true),
  );

  fireEvent.keyDown(picker.getByRole("searchbox", { name: "Search project documents" }), {
    key: "Escape",
  });
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Attach a project document" })).toBeNull(),
  );
  const signal = fetchMock.mock.calls.find(([url]) => String(url).startsWith("/api/doc"))?.[1]
    ?.signal;
  expect(signal?.aborted).toBe(true);
  await act(async () => {
    finish(Response.json(docFixture));
    await slow;
  });
  expect(drafted(store)).toEqual([]);
});

it("tells a commenter why the upload choice is off and keeps the document choice", async () => {
  const { store, panel } = await mount();
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  expect(choice.getAttribute("aria-disabled")).toBe("true");
  expect(choice.textContent).toContain("Editors and owners can upload files");
  const documents = screen.getByRole("menuitem", { name: "Attach a project document" });
  expect(documents.getAttribute("aria-disabled")).not.toBe("true");
});

it("tells an editor the planner is restarting, not that a role is missing, when uploads are off", async () => {
  const { store, panel } = await mount();
  act(() => store.set(stoppingAtom, true));
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  expect(choice.getAttribute("aria-disabled")).toBe("true");
  expect(choice.textContent).toContain("The planner is restarting");
  expect(choice.textContent).not.toContain("Editors and owners");
});
