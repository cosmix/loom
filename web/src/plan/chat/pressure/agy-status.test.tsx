import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { AgyStatus } from "@/plan/api/schema-pressure";

import { AgyStatusItem } from "./agy-status";

const status: AgyStatus = {
  model: "gemini-4-carbon",
  state: "running",
  report_path: null,
  error: null,
};

afterEach(cleanup);

it("shows the model and a screen-reader status while agy reviews", () => {
  const { container } = render(<AgyStatusItem status={status} />);

  expect(container.querySelector("p")?.textContent).toBe(status.model);
  expect(screen.getByRole("status").textContent).toBe("Agy is reviewing");
  expect(screen.getByRole("status").className).toContain("sr-only");
});

it("says the outcome once agy finished, and shows the caller's note while it runs", () => {
  const view = render(<AgyStatusItem status={status} note="2m in round 1" />);
  expect(view.container.querySelector("p")?.textContent).toBe(`${status.model} · 2m in round 1`);

  view.rerender(<AgyStatusItem status={{ ...status, state: "review_written" }} note="unused" />);
  expect(view.container.querySelector("p")?.textContent).toBe(`${status.model} · Review written`);
  expect(screen.queryByRole("status")).toBeNull();

  view.rerender(<AgyStatusItem status={{ ...status, state: "no_review" }} />);
  expect(view.container.querySelector("p")?.textContent).toBe(`${status.model} · No review`);
});

it("renders a failed run's error as text, never as markup", () => {
  const error = "<img src=x onerror=alert(1)> agy exited";
  const { container } = render(<AgyStatusItem status={{ ...status, state: "failed", error }} />);

  expect(container.querySelector("p")?.textContent).toBe(`${status.model} · Agy failed`);
  expect(container.querySelector("pre")?.textContent).toBe(error);
  expect(container.querySelector("img")).toBeNull();
});
