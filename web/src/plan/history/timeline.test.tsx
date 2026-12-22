import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import snapshot from "@/plan/api/fixtures/reviews-settle-snapshot.json";
import { hostedInfo, soloInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";

import type { HistoryPage, VersionView } from "./api";
import { HistoryPanel, type HistoryPanelProps } from "./timeline";

const PATH = "product/demo/index.md";
const ADA = { kind: "person", id: "ada", name: "Ada" } as const;

function version(id: string, patch: Partial<VersionView> = {}): VersionView {
  return {
    id,
    group: id,
    kind: "edit",
    made_at: 1_767_225_600_000,
    people: [{ role: "contributor", author: ADA }],
    added: 5,
    removed: 2,
    checkpoints: 1,
    ...patch,
  };
}

function stubHistory(answer: (query: URLSearchParams) => VersionView[], more = false) {
  const request = vi.fn((input: string) => {
    const url = new URL(input, "http://localhost");
    if (url.pathname === "/api/reviews/snapshot") {
      return Response.json({ error: "not_found" }, { status: 404 });
    }
    expect(url.pathname).toBe("/api/history");
    expect(url.searchParams.get("path")).toBe(PATH);
    return Response.json({
      feature: "demo",
      versions: answer(url.searchParams),
      more: more && !url.searchParams.has("before"),
    } satisfies HistoryPage);
  });
  vi.stubGlobal("fetch", request);
  return request;
}

function renderPanel(
  role: FeatureRole | "solo" = "viewer",
  actions: Partial<HistoryPanelProps> = {},
) {
  const store = storeWithServer(role === "solo" ? soloInfo() : hostedInfo());
  if (role !== "solo") store.set(featureRolesAtom, new Map([["demo", role]]));
  return render(
    <Provider store={store}>
      <MemoryRouter>
        <HistoryPanel path={`doc/${PATH}`} {...actions} />
      </MemoryRouter>
    </Provider>,
  );
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("loads older groups when the end of the first page scrolls into view", async () => {
  let intersect: (() => void) | undefined;
  class Observer {
    constructor(callback: IntersectionObserverCallback) {
      intersect = () =>
        callback(
          [{ isIntersecting: true } as IntersectionObserverEntry],
          this as unknown as IntersectionObserver,
        );
    }
    observe() {}
    disconnect() {}
  }
  vi.stubGlobal("IntersectionObserver", Observer);
  const recent = Array.from({ length: 50 }, (_, index) => version(`recent-${index}`));
  const request = stubHistory(
    (query) => (query.has("before") ? [version("oldest", { kind: "repository_change" })] : recent),
    true,
  );
  renderPanel();

  // Matching accessible names across 50 rows outlasts the 1 s default wait when the full suite
  // runs files in parallel; raise it here rather than globally, below vitest's 5 s test timeout.
  const wait = { timeout: 3000 };
  await screen.findByRole("button", { name: "Load older versions" }, wait);
  expect(screen.getAllByRole("checkbox")).toHaveLength(50);
  // The button can be in the DOM before the effect that observes it has run.
  await waitFor(() => expect(intersect).toBeDefined());
  act(() => intersect?.());
  // The Kind filter lists "Repository change" before any row does, so wait for the row itself.
  await screen.findByRole("checkbox", { name: /^Select Repository change/ }, wait);
  expect(screen.getAllByRole("checkbox")).toHaveLength(51);
  expect(
    request.mock.calls.map(([url]) => new URL(url, "http://localhost").searchParams.get("before")),
  ).toEqual([null, "recent-49"]);
});

it("starts from the newest page for each filter and retains known people", async () => {
  const request = stubHistory((query) => {
    if (query.get("kind") === "claude_turn") {
      return [
        version("turn", {
          kind: "claude_turn",
          people: [{ role: "contributor", author: { kind: "claude", chat: "chat-1" } }],
        }),
      ];
    }
    return [version("edit")];
  });
  renderPanel();
  await screen.findByRole("checkbox", { name: /^Select Edit/ });
  fireEvent.change(screen.getByLabelText("Kind"), { target: { value: "claude_turn" } });
  await screen.findByRole("checkbox", { name: /^Select Claude turn/ });
  expect(screen.getByText("· Chat chat-1")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Person"), { target: { value: "ada" } });
  await screen.findByRole("checkbox", { name: /^Select Claude turn/ });
  const queries = request.mock.calls.map(([url]) => new URL(url, "http://localhost").searchParams);
  expect(
    queries.map((query) => [query.get("kind"), query.get("person"), query.get("before")]),
  ).toEqual([
    [null, null, null],
    ["claude_turn", null, null],
    ["claude_turn", "ada", null],
  ]);
});

it("labels all kinds, marks settling and shows branch commit details", async () => {
  stubHistory(() => [
    version("edit"),
    version("turn", { kind: "claude_turn" }),
    version("seal", { kind: "settle", settled: true }),
    version("restore", { kind: "restore" }),
    version("repository", { kind: "repository_change" }),
    version("commit", {
      kind: "commit",
      commit: { author: "Grace", short_id: "abc0123", message: "Update the introduction" },
    }),
  ]);
  const { container } = renderPanel();
  const timeline = within(await screen.findByRole("list", { name: "Document versions" }));
  for (const kind of ["Edit", "Claude turn", "Settled", "Restore", "Repository change", "Commit"]) {
    expect(timeline.getByText(kind)).toBeTruthy();
  }
  expect(timeline.getByText("Grace")).toBeTruthy();
  expect(timeline.getByText("abc0123")).toBeTruthy();
  expect(timeline.getByText("Update the introduction")).toBeTruthy();
  expect(timeline.getAllByText("5 lines added, 2 lines removed")).toHaveLength(6);
  expect(container.querySelector('[data-glyph="settled"]')).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Restore" })).toBeNull();
});

it("names the restored version and marks a single-block restore", async () => {
  stubHistory(() => [
    version("restore-block", {
      kind: "restore",
      restored: { version: "abcdef0123456789", block: true },
    }),
    version("restore-whole", {
      kind: "restore",
      restored: { version: "0123456789abcdef", block: false },
    }),
  ]);
  renderPanel();
  const timeline = within(await screen.findByRole("list", { name: "Document versions" }));
  expect(timeline.getByText("abcdef0").parentElement?.parentElement?.textContent).toBe(
    "Restore from abcdef0 · one block",
  );
  expect(timeline.getByText("0123456").parentElement?.parentElement?.textContent).toBe(
    "Restore from 0123456",
  );
});

it("test_timeline_snapshot_shows_the_reviews_for_the_settle_version", async () => {
  const history = stubHistory(() => [
    version(snapshot.version, { kind: "settle", settled: true }),
    version("unsettle", { kind: "settle", settled: false }),
    version("edit"),
  ]);
  const approved = {
    ...snapshot.reviewers[0],
    person: { id: "grace", display_name: "Grace Hopper" },
    state: "approved",
  };
  const requested: string[] = [];
  vi.stubGlobal("fetch", (input: string) => {
    const url = new URL(input, "http://localhost");
    if (url.pathname !== "/api/reviews/snapshot") return history(input);
    requested.push(url.searchParams.get("version") ?? "");
    return Response.json({ ...snapshot, reviewers: [...snapshot.reviewers, approved] });
  });
  renderPanel("viewer");
  const heading = await screen.findByText("Reviews at settlement");
  const row = within(heading.closest("li")!);
  expect(row.getByText("Ada Lovelace").closest("li")?.textContent).toContain("Stale approval");
  expect(row.getByText("Grace Hopper").closest("li")?.textContent).toContain("Approved");
  expect(row.getByText("2 open threads")).toBeTruthy();
  expect(requested).toEqual([snapshot.version]);
});

it("expands a burst by group and compares the selected checkpoint with its predecessor", async () => {
  const previous = version("older");
  const newest = version("latest", {
    group: previous.id,
    checkpoints: 2,
    made_at: previous.made_at + 1,
  });
  const request = stubHistory((query) => (query.has("group") ? [newest, previous] : [newest]));
  const onCompare = vi.fn();
  const onRestore = vi.fn();
  renderPanel("editor", { onCompare, onRestore });
  const expand = await screen.findByRole("button", { name: "Show 2 checkpoints" });
  fireEvent.click(expand);
  const older = await screen.findByRole("checkbox", { name: /older$/ });
  expect(expand.getAttribute("aria-expanded")).toBe("true");
  expect(new URL(request.mock.calls[1][0], "http://localhost").searchParams.get("group")).toBe(
    "older",
  );

  fireEvent.click(screen.getByRole("checkbox", { name: /latest$/ }));
  fireEvent.click(screen.getByRole("button", { name: "Compare" }));
  await vi.waitFor(() =>
    expect(onCompare).toHaveBeenLastCalledWith({
      path: PATH,
      from: "older",
      to: "latest",
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Compare with current" }));
  expect(onCompare).toHaveBeenLastCalledWith({ path: PATH, from: "latest", to: "current" });
  fireEvent.click(screen.getByRole("button", { name: "Restore" }));
  expect(onRestore).toHaveBeenCalledWith({ path: PATH, version: "latest" });

  fireEvent.click(older);
  fireEvent.click(screen.getByRole("button", { name: "Compare" }));
  expect(onCompare).toHaveBeenLastCalledWith({ path: PATH, from: "older", to: "latest" });
});

it("compares against the preceding version across filtered groups", async () => {
  const request = stubHistory((query) =>
    query.has("before")
      ? [version("older", { kind: "settle", settled: true })]
      : [version("latest")],
  );
  const onCompare = vi.fn();
  renderPanel("viewer", { onCompare });
  await screen.findByRole("checkbox");
  fireEvent.change(screen.getByLabelText("Kind"), { target: { value: "edit" } });
  fireEvent.click(await screen.findByRole("checkbox"));
  fireEvent.click(screen.getByRole("button", { name: "Compare" }));

  await vi.waitFor(() =>
    expect(onCompare).toHaveBeenCalledWith({
      path: PATH,
      from: "older",
      to: "latest",
    }),
  );
  const query = new URL(request.mock.calls.at(-1)![0], "http://localhost").searchParams;
  expect(query.get("before")).toBe("latest");
  expect(query.has("kind")).toBe(false);
});

it("does not render a panel or request history in solo mode", () => {
  const request = stubHistory(() => []);
  const { container } = renderPanel("solo");
  expect(container.childElementCount).toBe(0);
  expect(request).not.toHaveBeenCalled();
});
