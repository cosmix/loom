import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import { quietPasses } from "./components-kit";
import { SettleControl } from "./settle-control";
import { SETTLE_WAIT_MS } from "./settle-flow";
import {
  HASH,
  S03,
  commitEnds,
  flow,
  mount,
  publishSettled,
  settle,
  registerSettleHarness,
} from "./settle-flow-kit";
import { COMMITTED_NOTE_MS } from "./settle-note";

registerSettleHarness();

it("a double click posts once and shows the working words", async () => {
  flow.writes = false;
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  fireEvent.click(button);
  const busy = await screen.findByRole("button", { name: "Settling…" });
  expect(busy).toBe(button);
  expect(busy.getAttribute("aria-busy")).toBe("true");
  expect(busy.getAttribute("aria-disabled")).toBe("true");
  await waitFor(() => expect(flow.posts).toHaveLength(1));
});

it("the button stays busy after a saved answer until the trace shows the new state", async () => {
  flow.writes = false;
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await waitFor(() => expect(flow.posts).toHaveLength(1));
  // The commit ends before the trace shows the new state: still busy, and still "Settling…".
  commitEnds("unchanged");
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(button.textContent).toBe("Settling…");
  expect(button.getAttribute("aria-busy")).toBe("true");
  fireEvent.click(button);
  expect(flow.posts).toHaveLength(1);

  publishSettled();
  await screen.findByRole("button", { name: "Settled" });
  expect(button.getAttribute("aria-busy")).toBeNull();
  expect(document.activeElement).toBe(button);
});

it("a commit that ends while the trace catches up reads Committed once the button is released", async () => {
  flow.writes = false;
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await screen.findByRole("button", { name: "Committing…" });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    commitEnds();
    // Still busy: the words stay the work's, and only the hidden status announces the commit.
    expect(button.textContent).toBe("Settling…");
    expect(button.getAttribute("aria-busy")).toBe("true");
    expect(screen.getByRole("status").textContent).toBe("Committed 0a1b2c3");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(COMMITTED_NOTE_MS);
    });
    expect(button.textContent).toBe("Settling…");
    // Released: "Committed" is drawn for its full time from here.
    publishSettled();
    expect(screen.getByRole("button", { name: "Committed 0a1b2c3" })).toBe(button);
    expect(button.getAttribute("aria-busy")).toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(COMMITTED_NOTE_MS - 1);
    });
    expect(button.textContent).toBe("Committed 0a1b2c3");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
  } finally {
    vi.useRealTimers();
  }
  expect(screen.getByRole("button", { name: "Settled" })).toBe(button);
});

it("a press as Committed gives way to the state is ignored, and one after it opens the menu", async () => {
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await screen.findByRole("button", { name: "Committing…" });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    commitEnds();
    expect(screen.getByRole("button", { name: "Committed 0a1b2c3" })).toBe(button);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(COMMITTED_NOTE_MS);
    });
  } finally {
    vi.useRealTimers();
  }
  expect(screen.getByRole("button", { name: "Settled" })).toBe(button);
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("false");
  await quietPasses();
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
});

it("an Unsettle from the menu shows its working words", async () => {
  flow.writes = false;
  const draft = flow.trace.documents.find((entry) => entry.path === S03);
  if (draft) draft.settle = "settled";
  mount(settle(S03));
  fireEvent.click(await screen.findByRole("button", { name: /^Settled/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Unsettle" }));
  await screen.findByRole("button", { name: "Unsettling…" });
  expect(flow.posts.map((params) => params.get("clear"))).toEqual(["1"]);
});

it("a trace that never catches up releases the button with a notice", async () => {
  flow.writes = false;
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    fireEvent.click(button);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTLE_WAIT_MS / 2);
    });
    expect(button.textContent).toBe("Committing…");
    commitEnds("unchanged");
    expect(button.textContent).toBe("Settling…");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTLE_WAIT_MS);
    });
  } finally {
    vi.useRealTimers();
  }
  expect(button.getAttribute("aria-busy")).toBeNull();
  expect(button.textContent).toBe("Mark settled");
  expect((await screen.findByRole("alert")).textContent).toMatch(/not caught up/);
});

it("a trace that shows the new state before the answer releases the button with the answer", async () => {
  flow.writes = false;
  flow.hold = { release: () => {} };
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await waitFor(() => expect(flow.posts).toHaveLength(1));
  // The watcher saw the write: the served trace and the one on screen both show it.
  const served = flow.trace.documents.find((entry) => entry.path === S03);
  if (served) served.settle = "settled";
  publishSettled();
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(button.textContent).toBe("Settling…");
  act(() => flow.hold?.release());
  await screen.findByRole("button", { name: "Committing…" });
  commitEnds("unchanged");
  await screen.findByRole("button", { name: "Settled" });
  expect(button.getAttribute("aria-busy")).toBeNull();
});

it("the button waits for the opened document's new hash, so the next press posts it", async () => {
  flow.writes = false;
  const view = mount(<SettleControl feature="demo" path={S03} hash={HASH} />);
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await waitFor(() => expect(flow.posts).toHaveLength(1));
  await new Promise((resolve) => setTimeout(resolve, 20));
  commitEnds("unchanged");
  publishSettled();
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(button.textContent).toBe("Settling…");
  view.rerender(<SettleControl feature="demo" path={S03} hash="sha256:after" />);
  await screen.findByRole("button", { name: "Settled" });
  await quietPasses();
  fireEvent.click(button);
  fireEvent.click(await screen.findByRole("button", { name: "Unsettle" }));
  await waitFor(() => expect(flow.posts).toHaveLength(2));
  expect(flow.posts[1]!.get("hash")).toBe("sha256:after");
});
