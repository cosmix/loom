import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, type AcceptSuggestionResult } from "@/plan/api/schema-comments";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { CommentThread } from "./thread";

const original = commentsViewSchema.parse(fixture).threads[0]!;
const suggestion = {
  id: "suggestion-1",
  against_text: "Use a blue heading.",
  replacement: "Use a green heading.",
  state: "pending" as const,
  answered_by: null,
  answered_at: null,
};
const thread = {
  ...original,
  anchors: original.anchors.slice(0, 1),
  comments: [{ ...original.comments[0]!, suggestion }],
};

function showThread(role: FeatureRole, ...answers: AcceptSuggestionResult[]) {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
  store.set(featureRolesAtom, new Map([["alpha", role]]));
  const fetch = vi.fn(async (_url: string, _init: RequestInit) => Response.json(answers.shift()));
  vi.stubGlobal("fetch", fetch);
  render(
    <Provider store={store}>
      <MemoryRouter>
        <CommentThread thread={thread} />
      </MemoryRouter>
    </Provider>,
  );
  return fetch;
}

function requestBody(fetch: ReturnType<typeof showThread>, call: number) {
  const [url, init] = fetch.mock.calls[call]!;
  expect(url).toBe("/api/comments/suggestion/accept");
  return JSON.parse(String(init.body)) as unknown;
}

function accept() {
  fireEvent.click(screen.getByRole("button", { name: "Accept" }));
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_read_suggestion_without_decision_controls_as_commenter", () => {
  const fetch = showThread("commenter");
  const diff = screen.getByRole("group", { name: "Suggested edit" });
  expect(within(diff).getByText("blue").className).toContain("diff-word");
  expect(within(diff).getByText("green").className).toContain("diff-word");
  expect(screen.queryByRole("button", { name: "Accept" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Reject" })).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});

it("test_confirm_changed_again_uses_the_newly_displayed_passage", async () => {
  const now = "Use a red heading.";
  const newer = "Use a purple heading.";
  const fetch = showThread(
    "editor",
    // oxlint-disable-next-line unicorn/no-thenable -- wire field name
    { outcome: "confirm_changed", now, then: suggestion.against_text },
    // oxlint-disable-next-line unicorn/no-thenable -- wire field name
    { outcome: "confirm_changed", now: newer, then: suggestion.against_text },
    { outcome: "applied" },
  );
  accept();
  const dialog = within(await screen.findByRole("dialog", { name: "This passage changed" }));
  expect(dialog.getByText(now)).toBeTruthy();
  expect(dialog.getByText(suggestion.against_text)).toBeTruthy();
  expect(dialog.getByText(suggestion.replacement)).toBeTruthy();
  fireEvent.click(dialog.getByRole("button", { name: "Confirm" }));
  expect(await dialog.findByText(newer)).toBeTruthy();
  fireEvent.click(dialog.getByRole("button", { name: "Confirm" }));
  expect(await screen.findByText("Suggestion accepted")).toBeTruthy();
  expect(requestBody(fetch, 0)).toEqual({ id: suggestion.id });
  expect(requestBody(fetch, 1)).toEqual({ id: suggestion.id, seen: now, confirm: "changed" });
  expect(requestBody(fetch, 2)).toEqual({ id: suggestion.id, seen: newer, confirm: "changed" });
});

it("test_save_with_errors_confirms_the_same_passage_after_changed_confirmation", async () => {
  const now = "Use a red heading.";
  const errors = ["Stage jobs must declare their files."];
  const fetch = showThread(
    "owner",
    // oxlint-disable-next-line unicorn/no-thenable -- wire field name
    { outcome: "confirm_changed", now, then: suggestion.against_text },
    { outcome: "confirm_invalid", errors },
    { outcome: "applied" },
  );
  accept();
  const changed = await screen.findByRole("dialog", { name: "This passage changed" });
  fireEvent.click(within(changed).getByRole("button", { name: "Confirm" }));
  const invalid = within(await screen.findByRole("dialog", { name: "Save with errors" }));
  expect(invalid.getByText(errors[0]!)).toBeTruthy();
  fireEvent.click(invalid.getByRole("button", { name: "Save with errors" }));
  expect(await screen.findByText("Suggestion accepted")).toBeTruthy();
  expect(requestBody(fetch, 2)).toEqual({ id: suggestion.id, seen: now, confirm: "invalid" });
});

it("test_cancel_confirmation_restores_focus_to_accept", async () => {
  showThread("editor", { outcome: "confirm_changed", now: "Use a red heading." });
  accept();
  const dialog = within(await screen.findByRole("dialog", { name: "This passage changed" }));
  fireEvent.click(dialog.getByRole("button", { name: "Cancel" }));
  await waitFor(() =>
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Accept" })),
  );
});

it("test_reject_remains_available_after_the_passage_disappears", async () => {
  const fetch = showThread("editor", { outcome: "removed" });
  accept();
  expect(await screen.findByText("The passage was removed")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Accept" })).toBeNull();
  fetch.mockResolvedValueOnce(
    Response.json({
      thread: {
        ...thread,
        comments: [{ ...thread.comments[0], suggestion: { ...suggestion, state: "rejected" } }],
      },
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Reject" }));
  expect(await screen.findByText("Suggestion rejected")).toBeTruthy();
  const [url, init] = fetch.mock.calls[1]!;
  expect(url).toBe("/api/comments/suggestion/reject");
  expect(JSON.parse(String(init.body))).toEqual({ id: suggestion.id });
});

it("test_reply_as_commenter_with_an_empty_replacement", async () => {
  const fetch = showThread("commenter");
  fetch.mockResolvedValueOnce(Response.json({ thread }));
  fireEvent.click(screen.getByRole("button", { name: "Reply" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Reply" }), {
    target: { value: "Remove this." },
  });
  fireEvent.click(screen.getByRole("checkbox", { name: "Suggest an edit" }));
  expect(screen.getByRole("textbox", { name: "Replacement text" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Post reply" }));
  await waitFor(() => expect(screen.getByText("Reply posted")).toBeTruthy());
  const [url, init] = fetch.mock.calls[0]!;
  expect(url).toBe("/api/comments/reply");
  expect(JSON.parse(String(init.body))).toEqual({
    thread: thread.id,
    body: "Remove this.",
    suggestion: { replacement: "" },
  });
});
