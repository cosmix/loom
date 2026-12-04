import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/history.json";

import { RestoreDialog, type RestoreTarget } from "./restore-dialog";

const { path, version } = fixture.restore_request;

function mount(preview = fixture.restore_preview, target: RestoreTarget = { path, version }) {
  const onRestored = vi.fn();
  const onCompareAgain = vi.fn();
  const post = vi.fn(() => Response.json(fixture.restore_reply));
  const read = vi.fn(() => Response.json(preview));
  vi.stubGlobal("fetch", (_url: string, init?: RequestInit) =>
    Promise.resolve(init?.method === "POST" ? post() : read()),
  );
  const request = vi.spyOn(globalThis, "fetch");
  render(
    <RestoreDialog
      target={target}
      onClose={vi.fn()}
      onRestored={onRestored}
      onCompareAgain={onCompareAgain}
    />,
  );
  return { request, read, post, onRestored, onCompareAgain };
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("names readers and the running turn, then refreshes while open", async () => {
  vi.useFakeTimers();
  const { read, request } = mount();
  await act(async () => {});
  expect(screen.getByText("Ada")).toBeTruthy();
  expect(screen.getByText("chat-1/turn-2")).toBeTruthy();
  expect(request.mock.calls[0]?.[0]).toBe(
    `/api/history/restore-preview?path=${encodeURIComponent(path)}&version=${version}`,
  );
  read.mockImplementation(() =>
    Response.json({
      ...fixture.restore_preview,
      open_by: [{ id: "sam", display_name: "Sam" }],
      running_turn: undefined,
    }),
  );
  await act(async () => {
    await vi.advanceTimersByTimeAsync(2_000);
  });
  expect(screen.getByText("Sam")).toBeTruthy();
  expect(screen.queryByText("chat-1/turn-2")).toBeNull();
});

it("submits a whole version with explicit approval when validation reports errors", async () => {
  const { request, onRestored } = mount({ ...fixture.restore_preview, has_errors: true });
  fireEvent.click(await screen.findByRole("button", { name: "Save with errors" }));
  await waitFor(() => expect(onRestored).toHaveBeenCalledOnce());
  const [url, init] = request.mock.calls.find(([, options]) => options?.method === "POST")!;
  expect(url).toBe("/api/history/restore");
  expect(JSON.parse(String(init?.body))).toEqual({ path, version, with_errors: true });
});

it("disables restoring a locked document", async () => {
  const { post } = mount({ ...fixture.restore_preview, locked: true });
  await screen.findByText(/locked and cannot be restored/);
  const confirm = screen.getByRole<HTMLButtonElement>("button", { name: "Restore version" });
  expect(confirm.disabled).toBe(true);
  expect(post).not.toHaveBeenCalled();
});

it.each([
  [409, "conflict", "This passage changed since the comparison."],
  [400, "bad_request", "No such block."],
])("asks to compare again after a block revert returns %s", async (status, error, message) => {
  const block: RestoreTarget["block"] = {
    to: fixture.restore_request.block.to,
    before: [6, 19],
    after: [6, 6],
    expected: "",
  };
  const { request, post, onCompareAgain } = mount(fixture.restore_preview, {
    path: `doc/${path}`,
    version,
    block,
  });
  post.mockImplementation(() => Response.json({ error, message }, { status }));
  await screen.findByText("Ada");
  fireEvent.click(
    within(screen.getByRole("dialog")).getByRole("button", { name: "Revert this block" }),
  );
  expect((await screen.findByRole("alert")).textContent).toContain(message);
  const init = request.mock.calls.find(([, options]) => options?.method === "POST")?.[1];
  expect(JSON.parse(String(init?.body))).toEqual({ path, version, with_errors: false, block });
  fireEvent.click(screen.getByRole("button", { name: "Compare again" }));
  expect(onCompareAgain).toHaveBeenCalledOnce();
});

it("shows a server refusal verbatim", async () => {
  const { post, onRestored } = mount();
  post.mockImplementation(() =>
    Response.json(
      {
        error: "forbidden_role",
        message: "You cannot restore this document.",
      },
      { status: 403 },
    ),
  );
  await screen.findByText("Ada");
  fireEvent.click(screen.getByRole("button", { name: "Restore version" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "You cannot restore this document.",
  );
  expect(onRestored).not.toHaveBeenCalled();
});
