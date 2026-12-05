import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { CommitChangesDialog } from "./commit-changes-dialog";

const FEATURE_QUERY = "feature=alpha-beta";
const PATH = "doc/product/alpha-beta/section_01.md";
const PLAN = "doc/plans/alpha-beta/PLAN-approvals.md";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function openDialog() {
  render(<CommitChangesDialog feature="alpha-beta" />);
  const trigger = screen.getByRole("button", { name: "Commit changes" });
  fireEvent.click(trigger);
  return { trigger, dialog: within(screen.getByRole("dialog", { name: "Commit changes" })) };
}

it("test_commit_uses_the_shown_paths_and_announces_the_synchronous_result", async () => {
  const commit = "a".repeat(40);
  const output = "2 files changed";
  const fetchApi = vi.fn(async (_url: string, init?: RequestInit) =>
    Response.json(init?.method === "POST" ? { ok: true, commit, output } : { paths: [PATH, PLAN] }),
  );
  vi.stubGlobal("fetch", fetchApi);
  const { trigger, dialog } = openDialog();

  const paths = await dialog.findByRole("list", { name: "Changed documents" });
  expect(
    within(paths)
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual([PATH, PLAN]);
  expect(fetchApi).toHaveBeenCalledWith(
    `/api/feature/changes?${FEATURE_QUERY}`,
    expect.objectContaining({ method: "GET" }),
  );
  const submit = dialog.getByRole("button", { name: "Commit changes" });
  expect(submit).toHaveProperty("disabled", true);
  fireEvent.change(dialog.getByRole("textbox", { name: "Commit message" }), {
    target: { value: "  Revise the planning documents  " },
  });
  fireEvent.click(submit);
  await waitFor(() => expect(dialog.getByRole("status").textContent).toContain(commit));
  expect(dialog.getByText(output)).toBeTruthy();
  expect(submit.getAttribute("aria-disabled")).toBe("true");
  expect(fetchApi).toHaveBeenLastCalledWith(
    `/api/feature/commit?${FEATURE_QUERY}`,
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({ paths: [PATH, PLAN], message: "Revise the planning documents" }),
    }),
  );
  fireEvent.click(dialog.getByRole("button", { name: "Close" }));
  await waitFor(() => expect(document.activeElement).toBe(trigger));
});

it("test_commit_displays_a_server_refusal_without_losing_the_message", async () => {
  const output = "not committed: the planner's git has no committer identity";
  vi.stubGlobal(
    "fetch",
    vi.fn(async (_url: string, init?: RequestInit) =>
      Response.json(
        init?.method === "POST" ? { ok: false, commit: null, output } : { paths: [PATH] },
      ),
    ),
  );
  const { dialog } = openDialog();
  const message = await dialog.findByRole("textbox", { name: "Commit message" });
  fireEvent.change(message, { target: { value: "Update section" } });
  fireEvent.click(dialog.getByRole("button", { name: "Commit changes" }));

  expect(await dialog.findByText(output)).toBeTruthy();
  expect(dialog.getByRole("status").textContent).toBe("Changes were not committed.");
  expect(message).toHaveProperty("value", "Update section");
});

it("test_commit_refreshes_stale_paths_without_resubmitting", async () => {
  const fetchApi = vi
    .fn<typeof fetch>()
    .mockResolvedValueOnce(Response.json({ paths: [PATH] }))
    .mockResolvedValueOnce(
      Response.json(
        { error: "invalid_paths", message: "Select current changes in this feature." },
        { status: 400 },
      ),
    )
    .mockResolvedValueOnce(Response.json({ paths: [PLAN] }));
  vi.stubGlobal("fetch", fetchApi);
  const { dialog } = openDialog();
  const message = await dialog.findByRole("textbox", { name: "Commit message" });
  fireEvent.change(message, { target: { value: "Update section" } });
  fireEvent.click(dialog.getByRole("button", { name: "Commit changes" }));

  expect(await dialog.findByText(PLAN)).toBeTruthy();
  expect(dialog.queryByText(PATH)).toBeNull();
  expect(dialog.getByRole("alert").textContent).toContain("Select current changes");
  expect(dialog.getByRole("textbox", { name: "Commit message" })).toHaveProperty(
    "value",
    "Update section",
  );
  expect(fetchApi.mock.calls.map(([, init]) => init?.method)).toEqual(["GET", "POST", "GET"]);
});

it.each([
  [{ paths: [] }, "No changed documents."],
  [{ paths: [17] }, "Invalid server response"],
])("test_commit_has_no_form_without_a_valid_nonempty_list (%j)", async (response, notice) => {
  const fetchApi = vi.fn(async () => Response.json(response));
  vi.stubGlobal("fetch", fetchApi);
  const { dialog } = openDialog();
  expect(await dialog.findByText(notice)).toBeTruthy();
  expect(dialog.queryByRole("textbox", { name: "Commit message" })).toBeNull();
  expect(fetchApi).toHaveBeenCalledTimes(1);
});
