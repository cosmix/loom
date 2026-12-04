import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import historyFixture from "@/plan/api/fixtures/history.json";
import { docRel, parseAddress } from "@/plan/files/address";
import { fetchHeadDiff, fetchTurnDiff } from "@/plan/files/api";
import { openDocAtom, previousOpenTextAtom } from "@/plan/files/atoms";
import type { ComparisonView, Passage } from "@/plan/history/api";
import { hostedInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";

import { DiffPage } from "./diff-page";
import { openDiff, openHistoryDiff } from "./open-diff";

vi.mock("@/plan/files/api", () => ({ fetchHeadDiff: vi.fn(), fetchTurnDiff: vi.fn() }));
vi.mock("./diff-view", () => ({
  DiffView: (p: {
    before: string | null;
    after: string | null;
    passages?: Passage[];
    onRevert?: (passage: Passage, opener: HTMLElement) => void;
  }) => (
    <div data-testid="diff">
      {`${p.before ?? "NULL"}|${p.after ?? "NULL"}`}
      {p.onRevert &&
        p.passages?.map((passage) => (
          <button
            key={passage.block}
            type="button"
            onClick={(event) => p.onRevert?.(passage, event.currentTarget)}
          >
            Choose block
          </button>
        ))}
    </div>
  ),
}));

const PATH = "doc/product/section_01.md";
const diff = (before: string | null, after: string | null) => ({
  ok: true as const,
  value: { path: PATH, before, after },
});
const notFound = { ok: false as const, status: 404, error: "not_found", message: "gone" };

function mount(props: Parameters<typeof DiffPage>[0], store = createStore(), address = "/") {
  return render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[address]}>
        <DiffPage {...props} />
      </MemoryRouter>
    </Provider>,
  );
}

beforeEach(() => {
  vi.mocked(fetchHeadDiff).mockReset().mockResolvedValue(diff("a", "b"));
  vi.mocked(fetchTurnDiff).mockReset();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("DiffPage", () => {
  it("fetches the head diff for head and the turn diff for turn", async () => {
    mount({ path: PATH, kind: "head" });
    expect((await screen.findByTestId("diff")).textContent).toBe("a|b");
    expect(fetchHeadDiff).toHaveBeenCalledWith(PATH);
    cleanup();
    vi.mocked(fetchTurnDiff).mockResolvedValue(diff(null, "made"));
    mount({ path: PATH, kind: "turn", turn: "s1/t2" });
    expect((await screen.findByTestId("diff")).textContent).toBe("NULL|made");
    expect(fetchTurnDiff).toHaveBeenCalledWith("s1/t2", PATH);
  });

  it("shows a deleted file", async () => {
    vi.mocked(fetchHeadDiff).mockResolvedValue(diff("last", null));
    mount({ path: PATH, kind: "head" });
    expect((await screen.findByTestId("diff")).textContent).toBe("last|NULL");
  });

  it("explains a missing turn diff and links to the head diff", async () => {
    vi.mocked(fetchTurnDiff).mockResolvedValue(notFound);
    mount({ path: PATH, kind: "turn", turn: "s1/t2" });
    expect(await screen.findByText(/loom plan restarted/)).toBeTruthy();
    const link = screen.getByRole("link", { name: /uncommitted diff/i });
    expect(link.getAttribute("href")).toBe(openDiff("head", PATH));
  });

  it("says a head 404 means the document is gone", async () => {
    vi.mocked(fetchHeadDiff).mockResolvedValue(notFound);
    mount({ path: PATH, kind: "head" });
    expect(await screen.findByText("This document no longer exists")).toBeTruthy();
  });

  it("offers Retry on other failures", async () => {
    vi.mocked(fetchHeadDiff).mockResolvedValueOnce({
      ok: false,
      status: 500,
      error: "x",
      message: "boom",
    });
    mount({ path: PATH, kind: "head" });
    (await screen.findByRole("button", { name: "Retry" })).click();
    expect((await screen.findByTestId("diff")).textContent).toBe("a|b");
  });

  it("diffs the open document against its previous text", async () => {
    const store = createStore();
    store.set(previousOpenTextAtom, { path: PATH, text: "before" });
    store.set(openDocAtom, { doc: { path: PATH, text: "after" } as never, seenHash: "h" });
    mount({ path: PATH, kind: "open" }, store);
    await waitFor(() => expect(screen.getByTestId("diff").textContent).toBe("before|after"));
  });

  it("reports no change when nothing was open before", () => {
    mount({ path: PATH, kind: "open" });
    expect(screen.getByText("Nothing changed while open")).toBeTruthy();
  });

  it("round-trips a turn id with a slash through openDiff and parseAddress", () => {
    const url = new URL(openDiff("turn", PATH, "sess/t3"), "http://x");
    const address = parseAddress({ pathname: url.pathname, search: url.search, hash: "" });
    expect(address).toMatchObject({ path: PATH, diff: "turn", turn: "sess/t3" });
  });
});

it.each([
  ["No such version.", true],
  ["No feature here.", false],
])("handles a hosted turn comparison 404 with message %s", async (message, fallback) => {
  const request = vi.fn(async (_url: string) =>
    Response.json({ error: "not_found", message }, { status: 404 }),
  );
  vi.stubGlobal("fetch", request);
  vi.mocked(fetchTurnDiff).mockResolvedValue(diff("original", "turn edit"));
  const turn = "s1/t2";
  mount({ path: PATH, kind: "turn", turn }, storeWithServer(hostedInfo()));
  if (fallback) {
    expect((await screen.findByTestId("diff")).textContent).toBe("original|turn edit");
    expect(fetchTurnDiff).toHaveBeenCalledWith(turn, PATH);
  } else {
    expect(await screen.findByText(message)).toBeTruthy();
    expect(fetchTurnDiff).not.toHaveBeenCalled();
  }
  const url = new URL(request.mock.calls[0][0], "http://localhost");
  expect(url.pathname).toBe("/api/history/compare");
  expect(url.searchParams.get("from")).toBe(`turn:${turn}`);
});

it.each([
  { after: "😀 Café\n\nÉdit.", range: [12, 18], expected: "Édit." },
  { after: "😀 Café\n\n", range: [12, 12], expected: "" },
] as const)(
  "sends the text at the passage's UTF-8 range $range",
  async ({ after, range, expected }) => {
    const version = "1".repeat(40);
    const passage: Passage = { block: 0, before: [12, 16], after: [...range] };
    const comparison: ComparisonView = {
      feature: "alpha",
      before: "😀 Café\n\nOld.",
      after,
      from: version,
      to: "current",
      passages: [passage],
      contributors: [],
    };
    const post = vi.fn((_body: unknown) => Response.json(historyFixture.restore_reply));
    vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
      if (url.startsWith("/api/history/compare?")) return Response.json(comparison);
      if (url.startsWith("/api/history/restore-preview?")) {
        return Response.json(historyFixture.restore_preview);
      }
      if (url === "/api/history/restore") return post(JSON.parse(String(init?.body)));
      throw new Error(`Unexpected request ${url}`);
    });
    const store = storeWithServer(hostedInfo());
    store.set(featureRolesAtom, new Map([["alpha", "editor"]]));
    mount({ path: PATH, kind: "head" }, store, openHistoryDiff(PATH, version));

    fireEvent.click(await screen.findByRole("button", { name: "Choose block" }));
    const dialog = within(screen.getByRole("dialog"));
    await dialog.findByText("Ada");
    fireEvent.click(dialog.getByRole("button", { name: "Revert this block" }));
    expect(post).toHaveBeenCalledWith({
      path: docRel(PATH),
      version,
      with_errors: false,
      block: { to: "current", before: passage.before, after: range, expected },
    });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  },
);

describe("DiffPage without a turn id", () => {
  it("shows the not-found state and fetches nothing", () => {
    vi.mocked(fetchTurnDiff).mockReset();
    for (const turn of [undefined, null, ""]) {
      mount({ path: PATH, kind: "turn", turn });
      expect(screen.getByText(/loom plan restarted/)).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
      cleanup();
    }
    expect(fetchTurnDiff).not.toHaveBeenCalled();
  });
});
