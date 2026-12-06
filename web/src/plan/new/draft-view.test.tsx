import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import draftsFixture from "@/plan/api/fixtures/kickoff-drafts.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import { sessionViewSchema } from "@/plan/api/schema-chat";
import { kickoffDraftViewSchema, type KickoffDraftDetail } from "@/plan/api/schema-kickoff";
import { snapshotAtom } from "@/plan/chat/model";
import { storeFor } from "@/plan/chat/panel-test-kit";
import { resetKickoffLanding } from "@/plan/new/kickoff-landing";
import { KickoffRoute } from "@/plan/new/kickoff-route";
import { draftTitle, kickoffSessionAtom } from "@/plan/new/kickoff-state";
import { kickoffDraftsAtom, planSocketAtom, projectAtom } from "@/plan/state/atoms";

import { chatSocket } from "./kickoff-route-kit";

vi.mock("@/plan/chat/panel", () => ({
  ChatRegistrations: () => <span>Chat registrations</span>,
  ChatPanel: () => <aside aria-label="Chat">Chat panel</aside>,
}));

const draft = kickoffDraftViewSchema.parse(draftsFixture.drafts[0]);
const ID = draft.session;
const detail: KickoffDraftDetail = {
  draft,
  shape: {
    size: "feature",
    name: "microvm-test-env",
    proposal: false,
    problem: "Tests need isolation.",
    decisions: ["Use a microvm per run."],
    questions: ["Which hypervisor?"],
    sections: [],
  },
  messages: ["I would like microvm support.", "Firecracker, probably."],
  written: [],
  committed: false,
};

let served: { status: number; body: unknown } = { status: 200, body: detail };

function mount(
  search: string,
  current: ReturnType<typeof liveSession> | null = null,
  drafts: Array<typeof draft> = [draft],
) {
  const store = storeFor();
  const socket = chatSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(snapshotAtom, { session: current, turns: [], queue: [], previous: null });
  store.set(kickoffSessionAtom, null);
  store.set(projectAtom, { checklists: [], standalone: [], moves: [] });
  store.set(kickoffDraftsAtom, drafts);
  const router = createMemoryRouter([{ path: "*", element: <KickoffRoute /> }], {
    initialEntries: [{ pathname: "/new", search }],
  });
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  return { store, socket, router };
}

function liveSession(id: string, state: "idle" | "ending" = "idle") {
  return sessionViewSchema.parse({ ...snapshotFixture.session, id, state });
}

beforeEach(() => {
  served = { status: 200, body: detail };
  resetKickoffLanding();
  vi.stubGlobal(
    "fetch",
    vi.fn<typeof fetch>().mockImplementation((input) => {
      const url = String(input);
      if (!url.startsWith("/api/kickoffs/")) {
        return Promise.resolve(new Response(JSON.stringify(treeFixture)));
      }
      expect(url).toBe(`/api/kickoffs/${ID}`);
      return Promise.resolve(new Response(JSON.stringify(served.body), { status: served.status }));
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("an ended draft opens read-only with what was settled and what the user typed", async () => {
  mount(`?session=${ID}`);
  expect(await screen.findByRole("heading", { name: "microvm-test-env" })).toBeTruthy();
  const messages = within(screen.getByRole("region", { name: "Your messages" }));
  expect(messages.getAllByRole("listitem").map((item) => item.textContent)).toEqual(
    detail.messages,
  );
  const row = (name: string) => within(screen.getByRole("region", { name }));
  expect(row("Problem").getByText("Tests need isolation.")).toBeTruthy();
  expect(row("Settled decisions").getByText("Use a microvm per run.")).toBeTruthy();
  expect(row("Open questions").getByText("Which hypervisor?")).toBeTruthy();
  expect(screen.queryByRole("textbox")).toBeNull();
});

it("a draft with no name is Untitled with the date it started", async () => {
  served = { status: 200, body: { ...detail, draft: { ...draft, name: null } } };
  mount(`?session=${ID}`);
  const heading = await screen.findByRole("heading", { level: 1 });
  expect(heading.textContent).toMatch(/^Untitled · /);
});

it("an unknown draft is an error with a way back to New work", async () => {
  served = { status: 404, body: { error: "unknown_draft", message: "No such draft" } };
  mount(`?session=${ID}`);
  expect(await screen.findByText("That draft is gone")).toBeTruthy();
  expect(screen.getByRole("link", { name: "Start new work" }).getAttribute("href")).toBe("/new");
});

it("a draft the server still runs waits for its conversation, no Continue", async () => {
  served = { status: 200, body: { ...detail, draft: { ...draft, live: true } } };
  mount(`?session=${ID}`);
  expect(await screen.findByRole("status", { name: "Opening the conversation" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Continue this draft" })).toBeNull();
});

it("a draft that stops running while its page waits is fetched again and shown", async () => {
  served = { status: 200, body: { ...detail, draft: { ...draft, live: true } } };
  const { store } = mount(`?session=${ID}`, null, [{ ...draft, live: true }]);
  expect(await screen.findByRole("status", { name: "Opening the conversation" })).toBeTruthy();

  served = { status: 200, body: detail };
  act(() => store.set(kickoffDraftsAtom, [{ ...draft, live: false }]));

  expect(await screen.findByRole("heading", { name: "microvm-test-env" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Continue this draft" })).toBeTruthy();
});

it("the draft leaving the list does not refetch it; only its stopping does", async () => {
  const { store } = mount(`?session=${ID}`);
  const fetched = () =>
    vi.mocked(fetch).mock.calls.filter(([url]) => String(url).startsWith("/api/kickoffs/")).length;
  await waitFor(() => expect(fetched()).toBe(1));

  act(() => store.set(kickoffDraftsAtom, []));
  await act(async () => {});
  expect(fetched()).toBe(1);

  act(() => store.set(kickoffDraftsAtom, [{ ...draft, live: false }]));
  await waitFor(() => expect(fetched()).toBe(2));
});

it("Continue this draft sends continue_kickoff and follows the new conversation", async () => {
  const { store, socket, router } = mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Continue this draft" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ type: "chat", command: "continue_kickoff", session: ID }),
  );
  await act(async () => socket.result());
  // The new kickoff's session arrives; the route moves this tab to its address.
  const next = liveSession("22222222-2222-4222-8222-222222222222");
  act(() => store.set(snapshotAtom, { session: next, turns: [], queue: [], previous: null }));
  await waitFor(() => expect(router.state.location.search).toBe(`?session=${next.id}`));
  expect(await screen.findByRole("log", { name: "Chat transcript" })).toBeTruthy();
  expect(store.get(kickoffSessionAtom)).toBeNull();
});

it("Discard asks first, then sends discard_kickoff and returns to New work", async () => {
  const { socket, router } = mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
  expect(socket.send).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Keep it" }));
  expect(screen.getByRole("button", { name: "Continue this draft" })).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  fireEvent.click(screen.getByRole("button", { name: "Discard for good" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ command: "discard_kickoff", session: ID, delete_files: false }),
  );
  await act(async () => socket.result());
  await waitFor(() => expect(router.state.location.search).toBe(""));
});

it("a refused command shows its reason and keeps the draft", async () => {
  const { socket } = mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Continue this draft" }));
  await act(async () => socket.result("Another chat is open"));
  expect(screen.getByRole("status").textContent).toBe("Another chat is open");
  expect(screen.getByRole("button", { name: "Continue this draft" })).toBeTruthy();
});

it("this tab's own start moves to its address once; /new then stays empty", async () => {
  const session = liveSession(ID);
  const { store, router } = mount("", session);
  store.set(kickoffSessionAtom, ID);
  await waitFor(() => expect(router.state.location.search).toBe(`?session=${ID}`));
  expect(store.get(kickoffSessionAtom)).toBeNull();

  await act(() => router.navigate("/new"));
  expect(screen.getByRole("heading", { name: "What do you want to build?" })).toBeTruthy();
  expect(router.state.location.search).toBe("");
});

it("a running kickoff is offered above the empty form and can be set aside", async () => {
  const running = { ...draft, name: null, live: true };
  const { socket } = mount("", liveSession(ID), [running]);
  const note = screen.getByText(
    (_, element) => element?.textContent === `${draftTitle(running)} is still open`,
  );
  expect(note).toBeTruthy();
  expect(screen.getByRole("textbox", { name: /What do you want to build/ })).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Set it aside" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ command: "set_aside_kickoff", session: ID, now: false }),
  );
  await act(async () => socket.result());
  expect(screen.queryByRole("button", { name: "Stop now" })).toBeNull();
});

it("while the kickoff is being set aside the notice says so and Stop now sends now: true", async () => {
  const running = { ...draft, name: null, live: true };
  const { store, socket } = mount("", liveSession(ID, "ending"), [running]);
  const note = screen.getByText(
    (_, element) => element?.textContent === `${draftTitle(running)} is being set aside…`,
  );
  expect(note).toBeTruthy();
  // The reason rides on the disabled button; its name stays "Set it aside".
  const aside = screen.getByRole("button", { name: "Set it aside" });
  expect(aside.getAttribute("aria-disabled")).toBe("true");
  expect(screen.getByText("Setting aside")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Stop now" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ command: "set_aside_kickoff", session: ID, now: true }),
  );
  await act(async () => socket.result());

  // The server stops running it: the notice goes with a store update, no remount.
  act(() => store.set(kickoffDraftsAtom, [{ ...running, live: false }]));
  expect(screen.queryByText(/being set aside/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop now" })).toBeNull();
});

it("an ending session of another draft leaves the notice as it was", () => {
  const running = { ...draft, name: null, live: true };
  mount("", liveSession("33333333-3333-4333-8333-333333333333", "ending"), [running]);
  expect(screen.queryByRole("button", { name: "Stop now" })).toBeNull();
  expect(screen.queryByText(/being set aside/)).toBeNull();
});

it("a draft that wrote files offers Delete, lists them and sends delete_files: true", async () => {
  const written = ["doc/plans/PLAN-microvm.md", "doc/plans/features/microvm/vision.md"];
  served = { status: 200, body: { ...detail, written, committed: false } };
  const { socket, router } = mount(`?session=${ID}`);
  expect(await screen.findByRole("heading", { name: "microvm-test-env" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Discard" })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  const confirm = within(screen.getByRole("group", { name: "Confirm delete" }));
  expect(confirm.getByText("Delete this draft and the files it wrote?")).toBeTruthy();
  for (const path of written) {
    expect(confirm.getByText(path).closest("ul")?.classList.contains("font-mono")).toBe(true);
  }
  expect(confirm.queryByText(/git history still has them/)).toBeNull();

  fireEvent.click(confirm.getByRole("button", { name: "Keep it" }));
  expect(socket.send).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ command: "discard_kickoff", session: ID, delete_files: true }),
  );
  await act(async () => socket.result());
  await waitFor(() => expect(router.state.location.search).toBe(""));
});

it("a draft with a committed file lists the files, says they stay and discards the draft alone", async () => {
  const written = ["doc/plans/PLAN-microvm.md", "doc/plans/briefs/microvm"];
  served = { status: 200, body: { ...detail, written, committed: true } };
  const { socket, router } = mount(`?session=${ID}`);
  expect(await screen.findByRole("heading", { name: "microvm-test-env" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  const confirm = within(screen.getByRole("group", { name: "Confirm discard" }));
  expect(
    confirm.getByText("Discard this draft? The files it wrote are committed and stay."),
  ).toBeTruthy();
  expect(confirm.getByText(written[0]!)).toBeTruthy();
  expect(
    confirm.getByText("Some of these files are committed; git history still has them."),
  ).toBeTruthy();
  expect(confirm.queryByRole("button", { name: "Delete for good" })).toBeNull();

  fireEvent.click(confirm.getByRole("button", { name: "Discard the draft" }));
  expect(socket.send).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ command: "discard_kickoff", session: ID, delete_files: false }),
  );
  await act(async () => socket.result());
  await waitFor(() => expect(router.state.location.search).toBe(""));
});

it("the committed note shows only for committed files, and a refusal keeps the draft", async () => {
  served = { status: 200, body: { ...detail, written: ["doc/plans/PLAN-microvm.md"] } };
  const { socket } = mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
  expect(screen.queryByText(/git history still has them/)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));
  await act(async () => socket.result("Files changed since they were written"));
  expect(screen.getByRole("status").textContent).toBe("Files changed since they were written");
  expect(screen.getByRole("group", { name: "Confirm delete" })).toBeTruthy();
});

it("the confirm takes focus, Escape or Keep it closes it, and focus returns to Discard", async () => {
  mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
  const group = screen.getByRole("group", { name: "Confirm discard" });
  expect(group.contains(document.activeElement)).toBe(true);
  fireEvent.click(within(group).getByRole("button", { name: "Keep it" }));
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Discard" }));

  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  fireEvent.keyDown(screen.getByRole("group", { name: "Confirm discard" }), { key: "Escape" });
  expect(screen.queryByRole("group", { name: "Confirm discard" })).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Discard" }));
});

it("Escape from a button inside the delete confirm closes it and refocuses Delete", async () => {
  served = { status: 200, body: { ...detail, written: ["doc/plans/PLAN-microvm.md"] } };
  const { socket } = mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
  const group = screen.getByRole("group", { name: "Confirm delete" });
  expect(group.contains(document.activeElement)).toBe(true);
  fireEvent.keyDown(within(group).getByRole("button", { name: "Delete for good" }), {
    key: "Escape",
  });
  expect(screen.queryByRole("group", { name: "Confirm delete" })).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Delete" }));
  expect(socket.send).not.toHaveBeenCalled();
});

it("the plan's bundle is listed as a folder, with everything in it", async () => {
  const bundle = "doc/plans/briefs/microvm";
  served = { status: 200, body: { ...detail, written: ["doc/plans/PLAN-microvm.md", bundle] } };
  mount(`?session=${ID}`);
  fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
  const confirm = within(screen.getByRole("group", { name: "Confirm delete" }));
  const items = confirm.getAllByRole("listitem").map((item) => item.textContent);
  expect(items).toEqual(["doc/plans/PLAN-microvm.md", `${bundle}/ and everything in it`]);
  expect(confirm.getByText(bundle).closest("ul")?.classList.contains("font-mono")).toBe(true);
});

it("the open notice is a polite live region that names Stop now while setting aside", () => {
  const running = { ...draft, name: null, live: true };
  const { store } = mount("", liveSession(ID), [running]);
  const note = screen.getByText(
    (_, element) => element?.textContent === `${draftTitle(running)} is still open`,
  );
  expect(note.getAttribute("aria-live")).toBe("polite");
  expect(screen.queryByText("Stop now skips its closing write.")).toBeNull();

  const ending = liveSession(ID, "ending");
  act(() => store.set(snapshotAtom, { session: ending, turns: [], queue: [], previous: null }));
  expect(note.textContent).toBe(`${draftTitle(running)} is being set aside…`);
  const hint = screen.getByText("Stop now skips its closing write.");
  expect(hint.getAttribute("aria-live")).toBe("polite");
});
