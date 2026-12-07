import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { expect, it, vi } from "vitest";

import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { routes } from "@/plan/router";
import { serverInfoAtom } from "@/plan/state/atoms";

import {
  FIRST_PLAN,
  S01,
  SCOPE,
  deepestHolding,
  follows,
  found,
  holding,
  hrefIs,
  patchDoc,
  renderRoutes,
  renderWithProject,
  trace,
  useContractFixtures,
} from "./trace-ui.contracts.helpers";

// The panel's desktop region, without its socket and transcript.
vi.mock("@/plan/chat/panel", async (original) => ({
  ...(await original<typeof import("@/plan/chat/panel")>()),
  ChatPanel: () => <aside aria-label="Chat" />,
  ChatRegistrations: () => null,
}));
// The footer's restore controls need a held session; these contracts read the rows beside them.
vi.mock("@/plan/chat/restore", () => ({ RestoreButton: () => null, RestoreAll: () => null }));
// Offers are observed, never run: no session starts in these contracts.
vi.mock("@/plan/offers/actions", async (original) => ({
  ...(await original<typeof import("@/plan/offers/actions")>()),
  runOffer: vi.fn(() => true),
}));

useContractFixtures();

it("a changed document offers See what changed", async () => {
  // Section 02 reads `revised` in the trace fixture.
  renderRoutes("/f/demo/product/section_02");
  await screen.findAllByRole("button", { name: /changed since you settled it/i });
  const named = (name: string) =>
    ["link", "button"].flatMap((role) => screen.queryAllByRole(role, { name }));
  await waitFor(() => expect(named("See what changed")).not.toEqual([]));
  expect(named("Changes since settled")).toEqual([]);
});

const BUILT = { kind: "changed_after", slug: "demo-first", built: "2026-10-17", base_commit: "b" };
const COMPARISON = {
  feature: "demo",
  before: "Earlier.",
  after: "Now.",
  from: "1".repeat(40),
  to: "current",
  passages: [],
  contributors: [],
};

/**
 * Hosted, with plan demo-first having built from the section it changed after (unless `notes` says
 * otherwise); the reader is the feature's `role`, an owner when none.
 */
function renderBuilt(
  path: string,
  options: {
    role?: "owner" | "viewer";
    notes?: unknown[];
    hold?: Promise<void>;
    /** The opened document answers as one the reader cannot edit (a locked document). */
    readOnly?: boolean;
  } = {},
): { urls: () => URL[]; router: ReturnType<typeof createMemoryRouter> } {
  const { role = "owner", notes = [BUILT], hold, readOnly = false } = options;
  const stubbed = globalThis.fetch;
  const asked: URL[] = [];
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
    const url = new URL(String(input), "http://localhost");
    asked.push(url);
    if (url.pathname === "/api/built")
      return (hold ?? Promise.resolve()).then(() => Response.json({ notes }));
    if (url.pathname === "/api/history/compare") return Promise.resolve(Response.json(COMPARISON));
    if (url.pathname === "/api/at-commit") {
      return Promise.resolve(
        Response.json({ path: url.searchParams.get("path"), text: "Before." }),
      );
    }
    if (readOnly && url.pathname === "/api/doc") {
      return Promise.resolve(stubbed(input, init))
        .then((response) => response.json())
        .then((doc) => Response.json({ ...doc, editable: false }));
    }
    return stubbed(input, init);
  });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  renderWithProject(<RouterProvider router={router} />, (store) => {
    store.set(serverInfoAtom, hostedInfo({ hosted: { open: role === "owner" } }));
    store.set(featureRolesAtom, new Map([["demo", role]]));
  });
  return { urls: () => asked, router };
}

const changeButtons = (header: HTMLElement) =>
  within(header).queryAllByRole("button", { name: /what changed/i });

/** The Status row saying the section changed since the plan was built. */
const builtNote = (header: HTMLElement) =>
  within(header).findByText(
    (_, node) =>
      node?.classList.contains("status-note__words") === true &&
      (node.textContent ?? "").startsWith("Changed since demo-first was built "),
  );

it("a revised section built by a plan has one See what changed, a menu of both comparisons", async () => {
  const { urls } = renderBuilt("/f/demo/product/section_02");
  const settle = await screen.findByRole("button", { name: "Changed since you settled it" });
  const header = settle.closest("header") as HTMLElement;
  const note = (await builtNote(header)).closest<HTMLElement>('[role="note"]')!;
  // The note only states and explains: What this means is its one button.
  expect(
    within(note)
      .getAllByRole("button")
      .map((button) => button.getAttribute("aria-label")),
  ).toEqual(["What this means"]);
  // The button turns into the menu button once the build notes are known.
  await waitFor(() =>
    expect(changeButtons(header)[0]?.getAttribute("aria-haspopup")).toBe("dialog"),
  );
  const [button] = changeButtons(header);
  // One See what changed, and nothing is a link.
  expect(within(header).queryAllByRole("link", { name: /changed|since settled/i })).toEqual([]);
  expect(changeButtons(header)).toHaveLength(1);

  fireEvent.click(button!);
  fireEvent.click(await screen.findByRole("button", { name: "Since demo-first was built" }));

  await screen.findByRole("dialog", { name: "Changed since demo-first was built" });
  expect(urls().some(({ pathname }) => pathname === "/api/at-commit")).toBe(true);
});

it("a settled section changed after its plan was built has the one button, opening that comparison", async () => {
  renderBuilt("/f/demo/product/section_01");
  const settle = await screen.findByRole("button", { name: /^Settled/ });
  const header = settle.closest("header") as HTMLElement;
  const button = await within(header).findByRole("button", { name: "See what changed" });
  expect(button.getAttribute("aria-haspopup")).toBeNull();
  expect(changeButtons(header)).toEqual([button]);

  fireEvent.click(button);

  await screen.findByRole("dialog", { name: "Changed since demo-first was built" });
});

const pageHeading = () =>
  found(
    () => [...document.querySelectorAll("header")].find((el) => el.querySelector("h1")),
    "the heading",
  );
const builtRequests = (urls: URL[]) => urls.filter(({ pathname }) => pathname === "/api/built");

it("the build note and the button share one /api/built request for a section heading", async () => {
  const { urls } = renderBuilt("/f/demo/product/section_02");
  const settle = await screen.findByRole("button", { name: "Changed since you settled it" });
  const header = settle.closest("header") as HTMLElement;
  await builtNote(header);
  await waitFor(() =>
    expect(changeButtons(header)[0]?.getAttribute("aria-haspopup")).toBe("dialog"),
  );

  expect(builtRequests(urls())).toHaveLength(1);
});

it("focus on See what changed survives the build notes arriving", async () => {
  let release: () => void = () => {};
  const hold = new Promise<void>((resolve) => (release = resolve));
  renderBuilt("/f/demo/product/section_02", { hold });
  const settle = await screen.findByRole("button", { name: "Changed since you settled it" });
  const header = settle.closest("header") as HTMLElement;
  const button = await within(header).findByRole("button", { name: "See what changed" });
  expect(button.getAttribute("aria-haspopup")).toBeNull();
  button.focus();

  release();

  await waitFor(() => expect(button.getAttribute("aria-haspopup")).toBe("dialog"));
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(changeButtons(header)).toEqual([button]);
  expect(document.activeElement).toBe(button);
});

it("a reader who does not own the section has the one button for its builds, no settled comparison", async () => {
  // Section 02 is revised, so an owner would also be offered the settled comparison.
  const { urls, router } = renderBuilt("/f/demo/product/section_02", { role: "viewer" });
  const header = await pageHeading();
  const button = await within(header).findByRole("button", { name: "See what changed" });
  expect(button.getAttribute("aria-haspopup")).toBeNull();
  expect(changeButtons(header)).toEqual([button]);
  const where = router.state.location;

  fireEvent.click(button);

  await screen.findByRole("dialog", { name: "Changed since demo-first was built" });
  expect(router.state.location).toBe(where);
  const asked = urls().map(({ pathname }) => pathname);
  expect(asked).not.toContain("/api/settled-version");
  expect(asked).not.toContain("/api/history/compare");
  expect(builtRequests(urls())).toHaveLength(1);
});

it("a reader on a plan heading asks for no build notes", async () => {
  const { urls } = renderBuilt("/f/demo/engineering/first", { role: "viewer" });
  const header = await pageHeading();
  await new Promise((resolve) => setTimeout(resolve, 50));

  expect(builtRequests(urls())).toEqual([]);
  expect(changeButtons(header)).toEqual([]);
});

it("an owner of a locked section has the one button for its builds beside the state", async () => {
  const { urls } = renderBuilt("/f/demo/product/section_01", { readOnly: true });
  const header = await pageHeading();
  const button = await within(header).findByRole("button", { name: "See what changed" });
  expect(within(header).queryByRole("button", { name: /^Settled/ })).toBeNull();
  expect(within(header).getAllByText("Settled").length).toBeGreaterThan(0);
  expect(changeButtons(header)).toEqual([button]);

  fireEvent.click(button);

  await screen.findByRole("dialog", { name: "Changed since demo-first was built" });
  expect(urls().map(({ pathname }) => pathname)).not.toContain("/api/history/compare");
});

it("an owner of a section that cannot be settled has the one button for its builds", async () => {
  patchDoc(S01, { settleable: false });
  renderBuilt("/f/demo/product/section_01");
  const header = await pageHeading();
  const button = await within(header).findByRole("button", { name: "See what changed" });
  expect(within(header).queryByRole("button", { name: /settled/i })).toBeNull();
  expect(changeButtons(header)).toEqual([button]);

  fireEvent.click(button);

  await screen.findByRole("dialog", { name: "Changed since demo-first was built" });
});

it("a reader who does not own the section has no button when no plan built from it", async () => {
  const { urls } = renderBuilt("/f/demo/product/section_01", { role: "viewer", notes: [] });
  const header = await pageHeading();
  await waitFor(() => expect(builtRequests(urls())).toHaveLength(1));
  await waitFor(() => expect(within(header).queryByText(/Loading build markers/)).toBeNull());

  expect(changeButtons(header)).toEqual([]);
  // The box stays mounted and empty: the state row's `:has(... :empty)` rule hides the row on it.
  const box = header.querySelector(".trace-settle-control");
  expect(box).not.toBeNull();
  expect(box?.childNodes.length).toBe(0);
});

it("a changed document says so once, on the settle button, with See what changed on its row", async () => {
  renderRoutes("/f/demo/product/section_02");
  const settle = await screen.findByRole("button", { name: "Changed since you settled it" });
  const header = settle.closest("header") as HTMLElement;
  // The state is the button's label: no chip or line of the heading repeats it.
  expect(within(header).getAllByText(/changed since you settled it/i)).toHaveLength(1);
  const row = settle.closest(".doc-heading-state") as HTMLElement;
  const changes = await within(row).findByRole("button", { name: "See what changed" });
  expect(changes.className).toBe(
    settle.className.replace(" trace-settle-button", " trace-changes"),
  );
});

it("the scope shows as a standfirst linking its stub", async () => {
  renderRoutes("/f/demo/product/section_03");
  const settle = await screen.findByRole("button", { name: "Mark settled" });
  const headers = () => [...document.querySelectorAll("header")];
  const header = await found(() => headers().find((el) => el.querySelector("h1")), "the heading");
  // Section 03's stub is its row in the vision's scope table.
  const scope = await found(() => deepestHolding(header, SCOPE)[0], "the vision row");
  expect(scope.closest("[hidden], details:not([open])")).toBeNull();
  expect(follows(scope, settle)).toBe(true);
  const from = within(header).getByRole("link", { name: /from the vision/i });
  expect(from.getAttribute("href")).toMatch(
    /^\/f\/demo\/(vision|source\/product\/demo\/index\.md)/,
  );
});

it("a plan page lists what it implements and its briefs", async () => {
  const files = ["build/r1.md", "build/r2.md", "verify/v1.md"];
  patchDoc(FIRST_PLAN, { bundle: files.map((rel) => `doc/plans/demo/briefs/first/${rel}`) });
  renderRoutes("/f/demo/engineering/first");
  const name = "What it implements";
  const blocks = () => ["region", "list"].flatMap((role) => screen.queryAllByRole(role, { name }));
  const block = await found(() => blocks()[0], name);
  // Plan first covers heading One of section 01; Three and Four are plan second's.
  await waitFor(() => expect(block.textContent).toMatch(/\bOne\b/));
  expect(block.textContent).not.toMatch(/\b(Three|Four)\b/);
  const briefs = await screen.findByRole("list", { name: "Briefs" });
  for (const file of files) expect(briefs.textContent).toContain(file.split("/").pop());
});

it("an opened passage says what covers it", async () => {
  // Heading two loses its cover, so sentence s2 rests on an uncovered heading.
  trace.headings.find((h) => h.path === S01 && h.anchor === "two")!.covered_by = [];
  renderRoutes("/f/demo/product/section_01");
  await screen.findByRole("document", { name: "Reading column" });
  const planLinks = (root: HTMLElement) =>
    within(root).queryAllByRole("link").filter(hrefIs("/f/demo/engineering/first"));
  const opener = await screen.findByRole("button", { name: /^Intent is written down/ });
  expect(planLinks(opener.parentElement!)).toEqual([]);
  fireEvent.click(opener);
  let line = await holding("Covered by");
  while (line.parentElement && within(line).queryAllByRole("link").length === 0) {
    line = line.parentElement;
  }
  expect(planLinks(line)).not.toEqual([]);
  fireEvent.click(await screen.findByRole("button", { name: /^Each stage names/ }));
  await holding("Not covered by any plan");
});

it("a document's source draws its trace head and reading column under distinct keys", async () => {
  const errors = vi.spyOn(console, "error").mockImplementation(() => undefined);
  try {
    renderRoutes("/f/demo/source/product/demo/section_03.md");
    await screen.findByRole("button", { name: "Mark settled" });
    const keyWarnings = errors.mock.calls.filter((call) => /same key/.test(String(call[0])));
    expect(keyWarnings).toEqual([]);
  } finally {
    errors.mockRestore();
  }
});
