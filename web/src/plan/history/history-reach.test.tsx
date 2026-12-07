import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import checklist from "@/plan/api/fixtures/checklist.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import tree from "@/plan/api/fixtures/files-tree.json";
import trace from "@/plan/api/fixtures/trace.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { FeatureSourcePage } from "@/plan/feature/document-page";
import { docChangedAtom } from "@/plan/files/atoms";
import { FileMode } from "@/plan/files/file-mode";
import { hostedInfo, soloInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { projectAtom } from "@/plan/state/atoms";

const PATH = "product/demo/section_02.md";
const DOC = { ...docFixture, path: `doc/${PATH}` };
const BEFORE = "Revision on screen.";
const AFTER = "Revision after the change.";
const FIRST = "1".repeat(40);
const SECOND = "2".repeat(40);

function readingStore(hosted: boolean) {
  const store = storeWithServer(hosted ? hostedInfo() : soloInfo());
  store.set(projectAtom, {
    checklists: [checklistViewSchema.parse({ ...checklist.checklists[0], feature: "demo" })],
    standalone: [],
    moves: [],
  });
  store.set(featureRolesAtom, new Map([["demo", "owner"]]));
  return store;
}

function Where() {
  const location = useLocation();
  return <output aria-label="Location">{location.pathname + location.search}</output>;
}

function mount(hosted = true, doc = DOC, address = `/f/demo/source/${PATH}`, savedText?: string) {
  const store = readingStore(hosted);
  let latest = doc;
  const request = vi.fn(async (input: string) => {
    const url = new URL(input, "https://planner.test");
    switch (url.pathname) {
      case "/api/tree":
        return Response.json(tree);
      case "/api/doc":
        return Response.json(latest);
      case "/api/trace/demo":
        return Response.json(trace);
      case "/api/history":
        return Response.json({ feature: "demo", versions: [], more: false });
      case "/api/history/compare":
        return Response.json({
          feature: "demo",
          before: url.searchParams.has("from") ? BEFORE : (savedText ?? latest.text),
          after: latest.text,
          from: latest.hash === doc.hash ? FIRST : SECOND,
          to: "current",
          passages: [],
          contributors: [],
        });
      default:
        return Response.json({ error: "not_found" }, { status: 404 });
    }
  });
  vi.stubGlobal("fetch", request);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[address]}>
        <Where />
        <Routes>
          <Route path="/f/:feature/source/*" element={<FeatureSourcePage />} />
          <Route path="/files/*" element={<FileMode />} />
        </Routes>
      </MemoryRouter>
    </Provider>,
  );
  const urls = () => request.mock.calls.map(([url]) => new URL(url, "https://planner.test"));
  const change = () =>
    act(() => {
      latest = { ...doc, text: AFTER, hash: "changed" };
      store.set(docChangedAtom, { [doc.path]: latest.hash });
    });
  return { urls, change };
}

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: true }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("opens History beside a hosted document and compares its settled version in place", async () => {
  const { urls } = mount();
  const history = await screen.findByRole("button", { name: "History" });
  fireEvent.click(history);
  await waitFor(() =>
    expect(
      urls().some(
        (url) => url.pathname === "/api/history" && url.searchParams.get("path") === PATH,
      ),
    ).toBe(true),
  );
  const close = screen.getByRole("button", { name: "Close history" });
  expect(document.activeElement).toBe(close);
  fireEvent.keyDown(close, { key: "Escape" });
  expect(document.activeElement).toBe(history);
  const where = () => screen.getByRole("status", { name: "Location", hidden: true }).textContent;
  const location = where();
  fireEvent.click(await screen.findByRole("button", { name: "See what changed" }));
  await screen.findByRole("group", { name: `Diff of doc/${PATH}` });
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(where()).toBe(location);
  expect(
    urls().some(
      (url) =>
        url.pathname === "/api/history/compare" &&
        url.searchParams.get("path") === PATH &&
        url.searchParams.get("from") === "settled" &&
        url.searchParams.get("to") === "current",
    ),
  ).toBe(true);
});

it("compares changed-while-open against the saved text that was on screen", async () => {
  const { urls, change } = mount(true, { ...DOC, text: BEFORE }, `/files/${PATH}`);
  await screen.findByText(BEFORE);
  await waitFor(() =>
    expect(urls().some(({ pathname }) => pathname === "/api/history/compare")).toBe(true),
  );
  await act(async () => {});
  change();
  fireEvent.click(
    await screen.findByRole("link", { name: "Compare", description: "Changed just now" }),
  );
  await screen.findByRole("group", { name: `Diff of doc/${PATH}` });
  expect(
    urls()
      .find(({ searchParams }) => searchParams.get("from") === FIRST)
      ?.searchParams.get("to"),
  ).toBe("current");
});

it("reads the newest saved version once per window however fast the text changes", async () => {
  const { urls, change } = mount(true, { ...DOC, text: BEFORE }, `/files/${PATH}`);
  await screen.findByText(BEFORE);
  const reads = () => urls().filter(({ pathname }) => pathname === "/api/history/compare");
  await waitFor(() => expect(reads()).toHaveLength(1));
  change();
  await screen.findByRole("link", { name: "Compare", description: "Changed just now" });
  await act(async () => new Promise((done) => setTimeout(done, 1_000)));
  expect(reads()).toHaveLength(1);
});

it("compares the two texts seen while open when the earlier text has no saved version", async () => {
  const { urls, change } = mount(
    true,
    { ...DOC, text: BEFORE },
    `/files/${PATH}`,
    "Older version.",
  );
  await screen.findByText(BEFORE);
  change();
  const link = await screen.findByRole("link", {
    name: "Compare",
    description: "Changed just now",
  });
  expect(link.getAttribute("href")).toBe(`/files/${PATH}?diff=open`);
  fireEvent.click(link);
  const diff = await screen.findByRole("group", { name: `Diff of doc/${PATH}` });
  expect(diff.textContent).toContain("on screen");
  expect(diff.textContent).toContain("after the change");
  expect(urls().some(({ searchParams }) => searchParams.has("from"))).toBe(false);
});

it("uses the full hosted turn key as a history comparison selector", async () => {
  const { urls } = mount(true, DOC, `/files/${PATH}?diff=turn&turn=session%2Fturn-2`);
  await screen.findByRole("group", { name: `Diff of doc/${PATH}` });
  expect(
    urls().some(
      (url) =>
        url.pathname === "/api/history/compare" &&
        url.searchParams.get("from") === "turn:session/turn-2",
    ),
  ).toBe(true);
});

it.each([
  [false, DOC],
  [true, { ...DOC, kind: "knowledge" }],
])(
  "hides History when hosted is %s and the document has no usable history",
  async (hosted, doc) => {
    const { urls } = mount(hosted, doc);
    await screen.findByRole("heading", { name: DOC.title, level: 1 });
    expect(screen.queryByRole("button", { name: "History" })).toBeNull();
    // The comparison is See what changed's own lookup of a revised document, not History's.
    const history = ({ pathname }: URL) =>
      pathname.startsWith("/api/history") && pathname !== "/api/history/compare";
    expect(urls().some(history)).toBe(false);
  },
);
