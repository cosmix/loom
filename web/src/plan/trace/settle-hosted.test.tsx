import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import preview from "@/plan/api/fixtures/reviews-settle-preview.json";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { reviewPanelIn } from "@/plan/reviews/state";
import { serverInfoAtom } from "@/plan/state/atoms";

import { flow, mount, registerSettleHarness, S03, settle } from "./settle-flow-kit";

registerSettleHarness();

function mountHosted(role: FeatureRole) {
  mount(settle(S03));
  act(() => {
    flow.store.set(featureRolesAtom, new Map([["demo", role]]));
    flow.store.set(serverInfoAtom, hostedInfo());
  });
}

function stubReviews(answerPreview: () => Response | Promise<Response>) {
  const fetchOther = globalThis.fetch;
  const settled = { by: { id: "p-owner", display_name: "Olu Owner" }, at: "today", version: "v1" };
  const request = vi.fn<typeof fetch>((input, init) => {
    const url = new URL(String(input), "http://localhost");
    if (url.pathname === "/api/reviews/settle-preview") {
      expect(init?.method).toBe("GET");
      expect(url.searchParams.get("feature")).toBe("demo");
      expect(url.searchParams.get("doc")).toBe(S03);
      return Promise.resolve(answerPreview());
    }
    if (url.pathname === "/api/reviews") {
      return Promise.resolve(
        Response.json({ doc_key: S03, doc_path: S03, settled, reviewers: [], open_threads: 2 }),
      );
    }
    return fetchOther(input, init);
  });
  vi.stubGlobal("fetch", request);
  return request;
}

const SAVED = {
  status: 200,
  body: {
    result: "saved",
    hash: "sha256:after",
    validation: null,
    commit: { state: "not_committed", reason: "hook refused" },
  },
};

it("test_settle_preview_owner_confirms_before_the_first_post", async () => {
  let resolvePreview!: (value: Response) => void;
  const pending = new Promise<Response>((resolve) => {
    resolvePreview = resolve;
  });
  stubReviews(() => pending);
  flow.settleAnswers = [SAVED];
  mountHosted("owner");

  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  // The button works while the reviews are read; the panel opens on what they hold.
  await waitFor(() => expect(opener.getAttribute("aria-busy")).toBe("true"));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(flow.posts).toHaveLength(0);

  resolvePreview(Response.json(preview));
  const dialog = within(await screen.findByRole("dialog", { name: "Settle with open items?" }));
  expect(dialog.getByText("There is a stale approval.")).toBeTruthy();
  expect(dialog.getByText("Ada Lovelace").closest("li")?.textContent).toContain("Stale approval");
  expect(dialog.getByText("2 open threads")).toBeTruthy();
  expect(flow.posts).toHaveLength(0);

  fireEvent.click(dialog.getByRole("button", { name: "Settle anyway" }));
  await waitFor(() => expect(flow.posts.map((query) => query.get("confirm"))).toEqual(["1"]));
  expect((await screen.findByRole("alert")).textContent).toContain("Settled, but not committed");
  await waitFor(() => {
    expect(reviewPanelIn(flow.store, "demo", S03)?.settled?.by.display_name).toBe("Olu Owner");
    expect(document.activeElement).toBe(opener);
  });
});

it("a hosted settle with nothing open posts at once and opens no panel", async () => {
  const request = stubReviews(() =>
    Response.json({ reviewers: preview.reviewers.slice(0, 0), open_threads: 0, warnings: [] }),
  );
  flow.settleAnswers = [SAVED];
  mountHosted("owner");
  fireEvent.click(await screen.findByRole("button", { name: "Mark settled" }));
  await waitFor(() => expect(flow.posts.map((query) => query.get("confirm"))).toEqual(["1"]));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(
    request.mock.calls.filter(([url]) => String(url).includes("/settle-preview?")),
  ).toHaveLength(1);
});

it("test_settle_preview_editor_has_no_action", () => {
  const request = stubReviews(() => Response.json(preview));
  mountHosted("editor");
  expect(screen.queryByRole("button", { name: "Mark settled" })).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(request.mock.calls.some(([url]) => String(url).includes("/settle-preview?"))).toBe(false);
});

it("test_settle_preview_malformed_response_cannot_confirm", async () => {
  stubReviews(() => Response.json({ reviewers: [], open_threads: 2 }));
  mountHosted("owner");
  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  const dialog = within(await screen.findByRole("dialog", { name: "Settle with open items?" }));
  expect((await dialog.findByRole("alert")).textContent).toContain("Could not load settle preview");
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Settle anyway" }).disabled).toBe(
    true,
  );
  fireEvent.click(dialog.getByRole("button", { name: "Not yet" }));
  await waitFor(() => expect(document.activeElement).toBe(opener));
  expect(flow.posts).toHaveLength(0);
});
