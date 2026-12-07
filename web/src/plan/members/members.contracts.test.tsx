import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, MemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import checklistFixture from "@/plan/api/fixtures/checklist.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import runStateFixture from "@/plan/api/fixtures/run-state.json";
import summaryPanelFixture from "@/plan/api/fixtures/summary-panel.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import {
  checklistViewSchema,
  featuresViewSchema,
  levelsViewSchema,
  rolesViewSchema,
  type ServerInfo,
} from "@/plan/api/schema";
import { traceViewSchema } from "@/plan/api/schema-trace";
import { desktopMedia } from "@/plan/header/shell-contracts-kit";
import { resetHomeAutoOpen, HomeRoute } from "@/plan/home/home";
import {
  connectFakeSocket,
  disposeSockets,
  hostedHello,
  hostedInfo,
  renderShell,
} from "@/plan/hosted/hosted-core-contracts-kit";
import { presentPeopleAtom } from "@/plan/members/presence";
import { routes } from "@/plan/router";
import { projectAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import type { FakeWebSocket } from "@/test/fake-web-socket";

// The panel's desktop region, without its socket and transcript; the dock decides where it mounts.
vi.mock("@/plan/chat/panel", async (original) => ({
  ...(await original<typeof import("@/plan/chat/panel")>()),
  ChatPanel: () => <aside aria-label="Chat" />,
  ChatRegistrations: () => null,
}));

type Store = ReturnType<typeof createStore>;

const SECTION = "doc/product/alpha/section_03.md";
const SECTION_ROUTE = "/f/alpha/source/product/alpha/section_03.md";
const SECTION_TITLE = "Alpha section three";
const HOSTED = {
  open: false,
  sign_out_url: "https://login.example.test/sign-out",
  needs_nickname: false,
};
const ADA = { id: "p-ada", display_name: "Ada Lovelace", email: "ada@example.test" };
const BO = { id: "p-bo", display_name: "Bo Lee", email: "bo@example.test" };
const CY = { id: "p-cy", display_name: "Cy Moore", email: "cy@example.test" };
const ALPHA = checklistViewSchema.parse({ ...checklistFixture.checklists[0]!, feature: "alpha" });
const BETA = checklistViewSchema.parse({ ...checklistFixture.checklists[0]!, feature: "beta" });

beforeEach(() => {
  localStorage.clear();
  desktopMedia();
});

afterEach(() => {
  disposeSockets();
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

type Call = { path: string; method: string };

function requestUrl(input: RequestInfo | URL): URL {
  const raw = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
  return new URL(raw, "http://localhost");
}

/** Stubs `fetch`: each pathname in `answers` returns its JSON; the summaries panel answers 200. */
function stubApi(answers: Record<string, () => unknown>): Call[] {
  const calls: Call[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const { pathname } = requestUrl(input);
      calls.push({ path: pathname, method: init?.method ?? "GET" });
      const answer = answers[pathname];
      const body = answer
        ? answer()
        : pathname.startsWith("/api/summaries/")
          ? summaryPanelFixture
          : null;
      const status = body === null ? 404 : 200;
      return new Response(JSON.stringify(body ?? { error: "not_found", message: "none" }), {
        status,
        headers: { "content-type": "application/json" },
      });
    }),
  );
  return calls;
}

function hostedStore(info: ServerInfo, checklists = [ALPHA]): Store {
  const store = createStore();
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  store.set(projectAtom, { checklists, standalone: [], moves: [] });
  return store;
}

function featuresView(role: string) {
  return featuresViewSchema.parse({
    features: [{ name: "alpha", has_vision: true, has_metaplan: false, checklist: ALPHA, role }],
    standalone: [],
    moves: [],
  });
}

/** The trace fixture's feature renamed to alpha, with section 03 a written, settleable draft. */
function alphaTrace() {
  const renamed = JSON.parse(JSON.stringify(traceFixture).replaceAll("demo", "alpha"));
  const trace = traceViewSchema.parse(renamed);
  Object.assign(
    trace.documents.find((doc) => doc.path === SECTION)!,
    {
      progress: "written",
      settleable: true,
    },
  );
  return trace;
}

function sectionDoc() {
  return {
    ...docFixture,
    path: SECTION,
    title: SECTION_TITLE,
    hash: "sha256:5e771ed0c0ffee",
    feature: "alpha",
  };
}

type Mounted = {
  router: ReturnType<typeof createMemoryRouter>;
  socket: FakeWebSocket;
  calls: Call[];
  setRole: (role: string) => void;
  fetches: () => number;
};

/** The whole planner on section 03 of alpha, whose /api/features answer gives `role`. */
async function mountSection(role: string): Promise<Mounted> {
  const info = hostedInfo();
  let current = role;
  const calls = stubApi({
    "/api/server": () => info,
    "/api/features": () => featuresView(current),
    "/api/tree": () => treeFixture,
    "/api/trace/alpha": () => alphaTrace(),
    "/api/doc": () => sectionDoc(),
    "/api/run/state": () => runStateFixture,
  });
  const store = hostedStore(info);
  initClient(store);
  const router = createMemoryRouter(routes, { initialEntries: [SECTION_ROUTE] });
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  const socket = await connectFakeSocket(store);
  await act(async () => {
    socket.open();
    socket.receiveJson(hostedHello(info));
  });
  return {
    router,
    socket,
    calls,
    setRole: (next) => {
      current = next;
    },
    fetches: () => calls.filter((call) => call.path === "/api/features").length,
  };
}

const named = (name: string | RegExp) =>
  ["link", "button"].flatMap((role) => screen.queryAllByRole(role, { name }));
const editControls = () => named("Edit");
// Settle controls are buttons; spine links name settle states ("Changed since you settled it").
const settleControls = () => screen.queryAllByRole("button", { name: /settle/i });

async function deliver(page: Mounted, frame: Record<string, unknown>) {
  await act(async () => page.socket.receiveJson(frame));
}

it("lowered-role-hides-controls", async () => {
  const page = await mountSection("editor");
  await screen.findByRole("link", { name: "Edit" });
  const opening = page.fetches();

  await deliver(page, { type: "members_changed", feature: "alpha" });
  await waitFor(() => expect(page.fetches()).toBeGreaterThan(opening));
  expect(editControls()).not.toHaveLength(0);
  expect(page.router.state.location.pathname).toBe(SECTION_ROUTE);

  const afterMembers = page.fetches();
  page.setRole("viewer");
  await deliver(page, { type: "membership_changed", feature: "alpha", role: "viewer" });
  await waitFor(() => expect(editControls()).toHaveLength(0));
  expect(page.fetches()).toBeGreaterThan(afterMembers);
  expect(page.router.state.location.pathname).toBe(SECTION_ROUTE);
});

it("viewer-sees-no-edit-controls", async () => {
  // The same page for an owner shows both controls, so their absence below is the role's doing.
  await mountSection("owner");
  await screen.findByRole("link", { name: "Edit" });
  await screen.findByRole("button", { name: "Mark settled" });
  disposeSockets();
  cleanup();
  vi.unstubAllGlobals();

  const page = await mountSection("viewer");
  await screen.findByRole("heading", { level: 1, name: SECTION_TITLE });
  await waitFor(() => expect(page.fetches()).toBeGreaterThan(0));
  await waitFor(() => expect(page.calls.some((c) => c.path === "/api/trace/alpha")).toBe(true));
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 50));
  });

  expect(editControls()).toEqual([]);
  expect(settleControls()).toEqual([]);
});

/** Opens the Roles dialog of alpha through the header, its /api/roles answering `view`. */
async function openRoles(view: Record<string, unknown>) {
  const info = hostedInfo();
  const answer = rolesViewSchema.parse({
    owners: [{ person: ADA }],
    grants: [{ person: BO, role: "editor" }],
    groups: [],
    pending: [],
    log: [],
    may_manage: false,
    groups_known: false,
    ...view,
  });
  stubApi({ "/api/server": () => info, "/api/roles": () => answer });
  const store = hostedStore(info);
  renderShell(store, "/f/alpha");
  fireEvent.click(await screen.findByRole("button", { name: /^roles$/i }));
  const dialog = await screen.findByRole("dialog", { name: /roles/i });
  return { dialog, store };
}

const hereNow = (root: HTMLElement) => within(root).queryAllByLabelText("Here now");

/** The largest ancestor of `node` that names none of `others`: the row a mark or name sits in. */
function rowAround(node: HTMLElement, others: string[]): HTMLElement {
  let row = node;
  while (row.parentElement && !others.some((n) => row.parentElement!.textContent?.includes(n))) {
    row = row.parentElement;
  }
  return row;
}

it("role-row-shows-presence", async () => {
  const { dialog, store } = await openRoles({});
  await within(dialog).findByText(BO.display_name);
  await within(dialog).findByText(ADA.display_name);
  expect(hereNow(dialog)).toHaveLength(0);

  // The set holds ids, which differ from display names, so a mark keyed by name cannot match.
  act(() => store.set(presentPeopleAtom, new Set([BO.id])));
  await waitFor(() => expect(hereNow(dialog)).toHaveLength(1));
  const row = rowAround(hereNow(dialog)[0]!, [ADA.display_name]);
  expect(row.textContent).toContain(BO.display_name);

  act(() => store.set(presentPeopleAtom, new Set()));
  await waitFor(() => expect(hereNow(dialog)).toHaveLength(0));
});

const ROLE_WORDS = /commenter|editor|owner|viewer/i;

/** The roles a select offers, by each option's value or text, sorted. */
function optionRoles(select: HTMLSelectElement): string[] {
  return Array.from(select.options)
    .map((option) => `${option.value} ${option.textContent}`.match(ROLE_WORDS)?.[0].toLowerCase())
    .filter((role): role is string => role !== undefined)
    .sort();
}

/** Text inputs labelled or hinted as taking a group. */
function groupInputs(root: HTMLElement): HTMLInputElement[] {
  const found = new Set<Element>([
    ...within(root).queryAllByLabelText(/group/i),
    ...within(root).queryAllByPlaceholderText(/group/i),
  ]);
  return [...found].filter((el): el is HTMLInputElement => el instanceof HTMLInputElement);
}

/** The select nearest after `input` in document order: the role select of the group field. */
function selectAfter(root: HTMLElement, input: HTMLElement): HTMLSelectElement {
  const after = Array.from(root.querySelectorAll("select")).find(
    (el) => input.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING,
  );
  if (!after) throw new Error("no role select follows the group field");
  return after;
}

async function managerDialog(groupsKnown: boolean) {
  const { dialog } = await openRoles({ may_manage: true, groups_known: groupsKnown });
  await within(dialog).findByText(/Everyone else who signs in can view this feature/);
  return dialog;
}

it("group-field-only-when-groups-reported", async () => {
  const unknown = await managerDialog(false);
  const selects = Array.from(unknown.querySelectorAll("select"));
  // The person grant field is there, offering owner; the group field is not.
  expect(selects.some((el) => optionRoles(el).includes("owner"))).toBe(true);
  expect(groupInputs(unknown)).toHaveLength(0);
  expect(selects.filter((el) => optionRoles(el).join() === "commenter,editor")).toHaveLength(0);
  cleanup();
  vi.unstubAllGlobals();

  const known = await managerDialog(true);
  const [input, ...rest] = groupInputs(known);
  expect(input).toBeDefined();
  expect(rest).toHaveLength(0);
  const select = selectAfter(known, input!);
  fireEvent.click(select);
  expect(optionRoles(select)).toEqual(["commenter", "editor"]);
});

const LEVEL_CONTROLS =
  "select, button, [role=button], [role=combobox], [role=menu], [role=menuitem]";
const controlsIn = (row: HTMLElement) => Array.from(row.querySelectorAll(LEVEL_CONTROLS));

/** Opens the person menu of ada, who is a superowner, with /api/levels answering `mayManage`. */
async function openAccount(hosted: Record<string, unknown>, mayManage: boolean) {
  const info = hostedInfo({
    you: { public_id: "0123456789abcdef", name: "Ada", person: ADA },
    hosted: { ...HOSTED, may_create: true, level: "superowner", ...hosted },
  });
  const view = levelsViewSchema.parse({
    people: [
      { person: ADA, level: "superowner", configured: false },
      { person: CY, level: "superowner", configured: false },
      { person: BO, level: null, configured: false },
    ],
    log: [],
    may_manage: mayManage,
  });
  stubApi({ "/api/server": () => info, "/api/levels": () => view });
  renderShell(hostedStore(info), "/");
  fireEvent.click(await screen.findByRole("button", { name: /Account menu/ }));
  return screen.findByRole("dialog", { name: "Account" });
}

const peopleItems = (root: HTMLElement) =>
  ["button", "menuitem", "link"].flatMap((role) =>
    within(root).queryAllByRole(role, { name: "People" }),
  );

/** Opens the People dialog from the person menu and returns each person's row by name. */
async function openPeople(mayManage: boolean) {
  const account = await openAccount({}, mayManage);
  expect(peopleItems(account)).toHaveLength(1);
  fireEvent.click(peopleItems(account)[0]!);
  const dialog = await screen.findByRole("dialog", { name: /people/i });
  const names = [ADA, BO, CY].map((person) => person.display_name);
  for (const name of names) await within(dialog).findByText(name);
  const row = (name: string) =>
    rowAround(
      within(dialog).getAllByText(name)[0]!,
      names.filter((other) => other !== name),
    );
  return { ada: row(ADA.display_name), bo: row(BO.display_name), cy: row(CY.display_name) };
}

it("people-dialog-controls-for-superowners", async () => {
  const managed = await openPeople(true);
  expect(controlsIn(managed.bo)).not.toHaveLength(0);
  expect(controlsIn(managed.ada)).not.toHaveLength(0);
  expect(controlsIn(managed.cy)).toHaveLength(0);
  cleanup();
  vi.unstubAllGlobals();

  const readOnly = await openPeople(false);
  for (const row of [readOnly.ada, readOnly.bo, readOnly.cy]) {
    expect(controlsIn(row)).toHaveLength(0);
  }
  cleanup();
  vi.unstubAllGlobals();

  const account = await openAccount({ open: true, level: undefined }, true);
  expect(within(account).getByRole("button", { name: "Change nickname" })).toBeTruthy();
  expect(peopleItems(account)).toHaveLength(0);
});

function renderHome(hosted: Record<string, unknown>) {
  const info = hostedInfo({ hosted: { ...HOSTED, ...hosted } });
  resetHomeAutoOpen();
  vi.stubGlobal(
    "fetch",
    vi.fn(() => new Promise(() => {})),
  );
  render(
    <Provider store={hostedStore(info, [ALPHA, BETA])}>
      <MemoryRouter>
        <HomeRoute />
      </MemoryRouter>
    </Provider>,
  );
}

const startCards = () => [
  ...named("Start a conversation"),
  ...screen.queryAllByText(/^Start a conversation$/),
];

it("start-card-needs-owner-level", async () => {
  renderHome({ may_create: false });
  await screen.findByRole("heading", { name: "alpha" });
  expect(startCards()).toEqual([]);
  cleanup();
  vi.unstubAllGlobals();

  renderHome({ may_create: true, level: "owner" });
  await screen.findByRole("heading", { name: "alpha" });
  expect(named("Start a conversation")).not.toHaveLength(0);
});
