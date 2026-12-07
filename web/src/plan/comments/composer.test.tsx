import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { CommentComposer } from "./composer";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_insert_selected_persons_display_name_at_mention", async () => {
  const fetch = vi.fn(async () =>
    Response.json({
      people: [{ id: "p-bo", display_name: "Bo Reyes", avatar: null, email: null }],
    }),
  );
  vi.stubGlobal("fetch", fetch);
  const post = vi.fn();
  render(<CommentComposer label="Reply" submitLabel="Post" onCancel={() => {}} onSubmit={post} />);
  const input = screen.getByRole("textbox", { name: "Reply" });
  fireEvent.change(input, { target: { value: "Hello @Bo", selectionStart: 9, selectionEnd: 9 } });
  fireEvent.click(await screen.findByRole("option", { name: /^Bo Reyes/ }));
  expect(fetch).toHaveBeenCalledWith("/api/people?q=Bo", expect.anything());
  expect((input as HTMLTextAreaElement).value).toBe("Hello @Bo Reyes ");
  expect(document.activeElement).toBe(input);
  fireEvent.click(screen.getByRole("button", { name: "Post" }));
  expect(post).toHaveBeenCalledWith("Hello @Bo Reyes ");
});

it("test_limit_comment_length_by_characters", () => {
  const post = vi.fn();
  render(
    <CommentComposer label="Comment" submitLabel="Post" onCancel={() => {}} onSubmit={post} />,
  );
  const input = screen.getByRole("textbox", { name: "Comment" });
  const button = screen.getByRole<HTMLButtonElement>("button", { name: "Post" });
  const body = "🥁".repeat(10_000);
  fireEvent.change(input, { target: { value: body } });
  expect(button.disabled).toBe(false);
  fireEvent.click(button);
  expect(post).toHaveBeenCalledWith(body);
  fireEvent.change(input, { target: { value: body + "a" } });
  expect(button.disabled).toBe(true);
  expect(screen.getByRole("status").textContent).toContain("10,000 characters");
});

it("test_placeholder_says_a_mention_notifies_someone", () => {
  render(
    <CommentComposer label="Comment" submitLabel="Post" onCancel={() => {}} onSubmit={() => {}} />,
  );
  const input = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Comment" });
  expect(input.placeholder).toMatch(/@name/);
  expect(input.placeholder).toMatch(/notif/);
});
