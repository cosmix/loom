import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import trace from "@/plan/api/fixtures/trace.json";
import { docRel } from "@/plan/files/address";
import { hostedInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";

import { SeeWhatChanged } from "./settled-changes";

type ChangesProps = Omit<Parameters<typeof SeeWhatChanged>[0], "look">;

const PLAN = "doc/plans/demo/PLAN-first.md";
const SECTION = "doc/product/demo/section_01.md";
const COMMIT = "abcd1234".repeat(5);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("compares a hosted section against the commit that settled its plan", async () => {
  const request = vi.fn(async (input: string) => {
    const url = new URL(input, "http://localhost");
    switch (url.pathname) {
      case "/api/trace/demo":
        return Response.json(trace);
      case "/api/settled-version":
        return Response.json({ commit: COMMIT });
      case "/api/at-commit":
        return Response.json({ path: SECTION, text: "Earlier section." });
      case "/api/doc":
        return Response.json({ ...docFixture, path: SECTION, text: "Current section." });
      default:
        return Response.json({ error: "not_found" }, { status: 404 });
    }
  });
  vi.stubGlobal("fetch", request);
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  render(
    <Provider store={storeWithServer(hostedInfo())}>
      <MemoryRouter>
        <SeeWhatChanged settled={PLAN} compare={SECTION} look="inline" />
      </MemoryRouter>
    </Provider>,
  );
  const link = screen.getByRole("link", { name: "See what changed" });
  await waitFor(() => expect(link.getAttribute("aria-disabled")).toBeNull());
  fireEvent.click(link);
  await screen.findByRole("group", { name: `Diff of ${SECTION}` });

  const urls = request.mock.calls.map(([url]) => new URL(url, "http://localhost"));
  const settled = urls.find(({ pathname }) => pathname === "/api/settled-version");
  expect(settled?.searchParams.get("path")).toBe(docRel(PLAN));
  const baseline = urls.find(({ pathname }) => pathname === "/api/at-commit");
  expect(baseline?.searchParams.get("commit")).toBe(COMMIT);
  expect(baseline?.searchParams.get("path")).toBe(SECTION);
});

function Where() {
  const location = useLocation();
  return <output aria-label="Location">{location.pathname + location.search}</output>;
}

function hostedRequest(compare: () => Response) {
  return vi.fn(async (input: string) => {
    const url = new URL(input, "http://localhost");
    if (url.pathname === "/api/trace/demo") return Response.json(trace);
    if (url.pathname === "/api/history/compare") return compare();
    return Response.json({ error: "not_found" }, { status: 404 });
  });
}

function renderHosted(look: "button" | "inline") {
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  render(
    <Provider store={storeWithServer(hostedInfo())}>
      <MemoryRouter initialEntries={["/f/demo/source/plan"]}>
        <Where />
        <SeeWhatChanged settled={PLAN} compare={PLAN} look={look} />
      </MemoryRouter>
    </Provider>,
  );
}

it.each(["button", "inline"] as const)(
  "a hosted document opens its settled comparison in a dialog without leaving the page (%s)",
  async (look) => {
    const compare = () =>
      Response.json({
        feature: "demo",
        before: "Earlier plan.",
        after: "Current plan.",
        from: "1".repeat(40),
        to: "current",
        passages: [],
        contributors: [],
      });
    const request = hostedRequest(compare);
    vi.stubGlobal("fetch", request);
    renderHosted(look);
    const control = await screen.findByRole(look === "button" ? "button" : "link", {
      name: "See what changed",
    });
    await waitFor(() => expect(control.getAttribute("aria-disabled")).toBeNull());
    const where = () => screen.getByRole("status", { name: "Location", hidden: true }).textContent;
    const before = where();
    fireEvent.click(control);

    await screen.findByRole("group", { name: `Diff of ${PLAN}` });
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(where()).toBe(before);
    const asked = request.mock.calls
      .map(([url]) => new URL(url, "http://localhost"))
      .find(({ pathname }) => pathname === "/api/history/compare");
    expect(asked?.searchParams.get("from")).toBe("settled");
    expect(asked?.searchParams.get("to")).toBe("current");
    expect(asked?.searchParams.get("path")).toBe(docRel(PLAN));
    expect(request.mock.calls.some(([url]) => String(url).includes("/api/settled-version"))).toBe(
      false,
    );
  },
);

it("a hosted document without a settled version stays disabled and says why", async () => {
  const gone = () =>
    Response.json({ error: "not_found", message: "No settled version." }, { status: 404 });
  vi.stubGlobal("fetch", hostedRequest(gone));
  renderHosted("button");
  const control = await screen.findByRole("button", { name: "See what changed" });
  await waitFor(() => expect(control.getAttribute("aria-disabled")).toBe("true"));
  expect(control.getAttribute("aria-describedby")).toBeTruthy();
  fireEvent.click(control);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText(/settled version was never committed/)).toBeTruthy();
});

const SLUG = "feat-review";
const BUILDS = [{ slug: SLUG, built: "2026-10-17", commit: COMMIT }];
const COMPARISON = {
  feature: "demo",
  before: "Earlier section.",
  after: "Current section.",
  from: "1".repeat(40),
  to: "current",
  passages: [],
  contributors: [],
};

/**
 * A hosted server that knows the section's settled version (unless `settled` is false); while
 * `fault.failing` is set its comparison answers a server error.
 */
function sectionServer(settled = true, fault = { failing: false }) {
  return vi.fn(async (input: string) => {
    const url = new URL(input, "http://localhost");
    switch (url.pathname) {
      case "/api/trace/demo":
        return Response.json(trace);
      case "/api/history/compare":
        if (fault.failing) {
          return Response.json({ error: "internal", message: "boom" }, { status: 500 });
        }
        return settled
          ? Response.json(COMPARISON)
          : Response.json({ error: "not_found", message: "No settled version." }, { status: 404 });
      case "/api/at-commit":
        return Response.json({ path: SECTION, text: "Earlier section." });
      case "/api/doc":
        return Response.json({ ...docFixture, path: SECTION, text: "Current section." });
      default:
        return Response.json({ error: "not_found" }, { status: 404 });
    }
  });
}

/** Mounts the control and returns what re-renders it with other props, under the same store. */
function renderSection(request: ReturnType<typeof sectionServer>, props: ChangesProps) {
  vi.stubGlobal("fetch", request);
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  const store = storeWithServer(hostedInfo());
  const tree = (next: ChangesProps) => (
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo/product/section_01"]}>
        <Where />
        <SeeWhatChanged look="button" {...next} />
      </MemoryRouter>
    </Provider>
  );
  const view = render(tree(props));
  return (next: ChangesProps) => view.rerender(tree(next));
}

const where = () => screen.getByRole("status", { name: "Location", hidden: true }).textContent;
const asked = (request: ReturnType<typeof sectionServer>, pathname: string) =>
  request.mock.calls
    .map(([url]) => new URL(url, "http://localhost"))
    .filter((url) => url.pathname === pathname);

it("two comparisons are one button with a menu, each choice opening the one dialog in place", async () => {
  const request = sectionServer();
  renderSection(request, { settled: SECTION, compare: SECTION, builds: BUILDS });
  const button = await screen.findByRole("button", { name: "See what changed" });
  expect(button.getAttribute("aria-haspopup")).toBe("dialog");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryAllByRole("link")).toEqual([]);
  const location = where();

  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  await screen.findByRole("dialog", { name: "See what changed" });
  await waitFor(() => expect(screen.queryByText(/Looking for the settled version/)).toBeNull());
  const items = screen.getAllByRole("button").filter((item) => item !== button);
  expect(items.map((item) => item.textContent)).toEqual([
    "Since you settled it",
    `Since ${SLUG} was built`,
  ]);
  expect(screen.getByText("Built 2026-10-17")).toBeTruthy();

  fireEvent.click(items[0]!);
  await screen.findByRole("dialog", { name: "Since this document was settled" });
  await screen.findByRole("group", { name: `Diff of ${SECTION}` });
  expect(asked(request, "/api/history/compare")[0]?.searchParams.get("from")).toBe("settled");
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(button));

  fireEvent.click(button);
  fireEvent.click(await screen.findByRole("button", { name: `Since ${SLUG} was built` }));
  await screen.findByRole("dialog", { name: `Changed since ${SLUG} was built` });
  await screen.findByRole("group", { name: `Diff of ${SECTION}` });
  expect(asked(request, "/api/at-commit")[0]?.searchParams.get("commit")).toBe(COMMIT);
  expect(where()).toBe(location);
});

it("one comparison opens the dialog straight from the button, with no menu", async () => {
  const request = sectionServer();
  renderSection(request, { settled: null, compare: SECTION, builds: BUILDS });
  const button = await screen.findByRole("button", { name: "See what changed" });
  expect(button.getAttribute("aria-haspopup")).toBeNull();
  expect(button.getAttribute("aria-disabled")).toBeNull();

  fireEvent.click(button);

  await screen.findByRole("dialog", { name: `Changed since ${SLUG} was built` });
  expect(asked(request, "/api/history/compare")).toEqual([]);
  expect(asked(request, "/api/settled-version")).toEqual([]);
});

it("a choice that cannot open is disabled in the menu, says why and does nothing", async () => {
  renderSection(sectionServer(false), { settled: SECTION, compare: SECTION, builds: BUILDS });
  const button = await screen.findByRole("button", { name: "See what changed" });
  fireEvent.click(button);
  const settled = await screen.findByRole("button", { name: "Since you settled it" });
  await screen.findByText(/The settled version was never committed/);
  expect(settled.getAttribute("aria-disabled")).toBe("true");
  expect(
    screen.getByRole("button", { name: `Since ${SLUG} was built` }).getAttribute("aria-disabled"),
  ).toBeNull();

  fireEvent.click(settled);

  expect(screen.queryByRole("dialog", { name: "Since this document was settled" })).toBeNull();
  expect(screen.getByRole("dialog", { name: "See what changed" })).toBeTruthy();
});

it("the button is disabled, with its reason beneath, only when no comparison can open", async () => {
  const builds = [{ slug: SLUG, built: "2026-10-17", commit: null }];
  renderSection(sectionServer(false), { settled: SECTION, compare: SECTION, builds });
  const button = await screen.findByRole("button", { name: "See what changed" });
  await waitFor(() => expect(button.getAttribute("aria-disabled")).toBe("true"));
  await screen.findByText(/No commit before the build date/);
  expect(button.getAttribute("aria-describedby")).toBeTruthy();

  fireEvent.click(button);

  expect(screen.queryByRole("dialog")).toBeNull();
  expect(button.getAttribute("aria-expanded")).toBe("false");
});

const failedNote = /The settled version did not load: boom\./;

it("a failed settled lookup stays a choice in the menu: its note says so and choosing it asks again", async () => {
  const fault = { failing: true };
  renderSection(sectionServer(true, fault), { settled: SECTION, compare: SECTION, builds: BUILDS });
  const button = await screen.findByRole("button", { name: "See what changed" });
  fireEvent.click(button);
  await screen.findByText(failedNote);
  const settled = screen.getByRole("button", { name: "Since you settled it" });
  expect(settled.getAttribute("aria-disabled")).toBeNull();
  expect(screen.getByText(/Select it to try again/)).toBeTruthy();
  fault.failing = false;

  fireEvent.click(settled);

  await waitFor(() => expect(button.getAttribute("aria-expanded")).toBe("false"));
  fireEvent.click(button);
  await screen.findByText(/^Version 1{7}/);
  expect(screen.queryByText(failedNote)).toBeNull();
});

it("a failed settled lookup beside a build that cannot open leaves the button enabled, to choose it again", async () => {
  const fault = { failing: true };
  const builds = [{ slug: SLUG, built: "2026-10-17", commit: null }];
  renderSection(sectionServer(true, fault), { settled: SECTION, compare: SECTION, builds });
  const button = await screen.findByRole("button", { name: "See what changed" });
  fireEvent.click(button);
  await screen.findByText(failedNote);
  expect(button.getAttribute("aria-disabled")).toBeNull();
  const built = screen.getByRole("button", { name: `Since ${SLUG} was built` });
  expect(built.getAttribute("aria-disabled")).toBe("true");
  fault.failing = false;

  fireEvent.click(screen.getByRole("button", { name: "Since you settled it" }));

  await waitFor(() => expect(button.getAttribute("aria-expanded")).toBe("false"));
  fireEvent.click(button);
  await screen.findByText(/^Version 1{7}/);
});

it("a lone failed settled lookup says beside the button that a press asks again", async () => {
  const fault = { failing: true };
  const request = sectionServer(true, fault);
  renderSection(request, { settled: SECTION, compare: SECTION });
  const button = await screen.findByRole("button", { name: "See what changed" });
  await screen.findByText(/did not load: boom\. Select See what changed to try again\./);
  expect(button.getAttribute("aria-disabled")).toBeNull();
  expect(button.getAttribute("aria-describedby")).toBeTruthy();
  fault.failing = false;

  fireEvent.click(button);

  await waitFor(() => expect(screen.queryByText(/did not load/)).toBeNull());
  await waitFor(() => expect(button.getAttribute("aria-busy")).toBeNull());
  fireEvent.click(button);
  await screen.findByRole("dialog", { name: "Since this document was settled" });
});

it("a comparison stays open until the reader closes it and does not reopen when offered again", async () => {
  const rerender = renderSection(sectionServer(), {
    settled: null,
    compare: SECTION,
    builds: BUILDS,
  });
  fireEvent.click(await screen.findByRole("button", { name: "See what changed" }));
  const name = `Changed since ${SLUG} was built`;
  await screen.findByRole("dialog", { name });

  rerender({ settled: null, compare: SECTION, builds: [] });
  expect(screen.getByRole("dialog", { name })).toBeTruthy();
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  rerender({ settled: null, compare: SECTION, builds: BUILDS });

  await screen.findByRole("button", { name: "See what changed" });
  expect(screen.queryByRole("dialog")).toBeNull();
});
