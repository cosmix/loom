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

it("test_settle_preview_owner_confirms_before_the_first_post", async () => {
  let resolvePreview!: (value: Response) => void;
  const pending = new Promise<Response>((resolve) => {
    resolvePreview = resolve;
  });
  stubReviews(() => pending);
  flow.settleAnswers = [
    {
      status: 200,
      body: {
        result: "saved",
        hash: "sha256:after",
        validation: null,
        commit: { state: "not_committed", reason: "hook refused" },
      },
    },
  ];
  mountHosted("owner");

  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  const dialog = within(await screen.findByRole("dialog", { name: "Settle document?" }));
  const confirm = dialog.getByRole<HTMLButtonElement>("button", { name: "Mark settled" });
  expect(confirm.disabled).toBe(true);
  expect(flow.posts).toHaveLength(0);

  resolvePreview(Response.json(preview));
  await dialog.findByText("There is a stale approval.");
  expect(dialog.getByText("Ada Lovelace").closest("li")?.textContent).toContain("Stale approval");
  expect(dialog.getByText("2 open threads")).toBeTruthy();
  expect(confirm.disabled).toBe(false);

  fireEvent.click(confirm);
  await waitFor(() => expect(flow.posts.map((query) => query.get("confirm"))).toEqual(["1"]));
  expect((await screen.findByRole("alert")).textContent).toContain("Settled, but not committed");
  await waitFor(() => {
    expect(reviewPanelIn(flow.store, "demo", S03)?.settled?.by.display_name).toBe("Olu Owner");
    expect(document.activeElement).toBe(opener);
  });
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
  const dialog = within(await screen.findByRole("dialog", { name: "Settle document?" }));
  expect((await dialog.findByRole("alert")).textContent).toContain("Could not load settle preview");
  expect(dialog.getByRole<HTMLButtonElement>("button", { name: "Mark settled" }).disabled).toBe(
    true,
  );
  fireEvent.click(dialog.getByRole("button", { name: "Not yet" }));
  await waitFor(() => expect(document.activeElement).toBe(opener));
  expect(flow.posts).toHaveLength(0);
});
