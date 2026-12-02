import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import {
  HASH,
  S03,
  kit,
  mount,
  patchDoc,
  quietPasses,
  resetKit,
  settlePosts,
} from "./components-kit";
import { SettleControl } from "./settle-control";

// The settle button's guard against presses that land on words which changed under the pointer.

const STALE = "the planning view is catching up with the document; try again in a moment";

beforeEach(resetKit);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function settledControl(): Promise<HTMLElement> {
  patchDoc(S03, { settle: "settled" });
  mount(<SettleControl feature="demo" path={S03} hash={HASH} />);
  return screen.findByRole("button", { name: "Settled" });
}

it("a double click on the button opens its menu and leaves it open", async () => {
  const button = await settledControl();
  fireEvent.click(button);
  fireEvent.click(button);
  expect(await screen.findByRole("dialog", { name: "Settled" })).toBeTruthy();
  expect(button.getAttribute("aria-expanded")).toBe("true");
  // Past the moment, a press closes it as before.
  await quietPasses();
  fireEvent.click(button);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

it("a press as the button comes back to rest is ignored, and one after it opens the menu", async () => {
  kit.settleAnswers = [{ status: 409, body: { error: "stale", message: STALE } }];
  const button = await settledControl();
  fireEvent.click(button);
  fireEvent.click(
    within(await screen.findByRole("dialog")).getByRole("button", { name: "Unsettle" }),
  );
  expect((await screen.findByRole("alert")).textContent).toBe(STALE);
  expect(button.getAttribute("aria-busy")).toBeNull();
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("false");
  await quietPasses();
  fireEvent.click(button);
  await screen.findByRole("dialog", { name: "Settled" });
  expect(settlePosts()).toHaveLength(1);
});

it("a busy button keeps its chevron's room and keeps every label stacked in it", async () => {
  const button = await settledControl();
  fireEvent.click(button);
  fireEvent.click(
    within(await screen.findByRole("dialog")).getByRole("button", { name: "Unsettle" }),
  );
  // Checked before the answer, which turns the words to the commit's.
  expect(screen.getByRole("button", { name: "Unsettling…" })).toBe(button);
  expect(button.getAttribute("data-phase")).toBe("unsettling");
  expect(button.querySelector(".trace-menu-chevron")?.getAttribute("data-hidden")).toBe("true");
  const labels = [...button.querySelectorAll(".trace-settle-label")];
  expect(labels.map((label) => label.getAttribute("data-label"))).toEqual([
    "rest",
    "settling",
    "unsettling",
    "committing",
    "committed",
  ]);
  // Only the active label is named; the others hold their width with words drawn by CSS.
  expect(labels.filter((label) => label.getAttribute("aria-hidden") === null)).toHaveLength(1);
  expect(button.querySelector('[data-words="Settled"]')).not.toBeNull();
});
