import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import summaryFixture from "@/plan/api/fixtures/concept-summary.json";
import { conceptPageSchema } from "@/plan/api/schema-concept";
import { PageHeading } from "@/plan/concept/page-heading";

import { quietPasses } from "./components-kit";
import { SettleControl } from "./settle-control";
import { LATE_NOTICE, SETTLE_WAIT_MS } from "./settle-flow";
import {
  HASH,
  S02,
  S03,
  STALE_MESSAGE,
  UNRESOLVED,
  commitEnds,
  flow,
  mount,
  publishSettled,
  settle,
  registerSettleHarness,
} from "./settle-flow-kit";
import { COMMITTED_NOTE_MS } from "./settle-note";

registerSettleHarness();

it("a stale answer shows the server's message", async () => {
  flow.settleAnswers = [{ status: 409, body: { error: "stale", message: STALE_MESSAGE } }];
  mount(settle(S03));
  fireEvent.click(await screen.findByRole("button", { name: "Mark settled" }));
  const notice = await screen.findByRole("alert");
  expect(notice.textContent).toBe(STALE_MESSAGE);
});

it("an unresolved answer for a document left behind does not open a dialog on the next", async () => {
  flow.settleAnswers = [{ status: 409, body: UNRESOLVED }];
  flow.hold = { release: () => {} };
  const view = mount(settle(S03));
  fireEvent.click(await screen.findByRole("button", { name: "Mark settled" }));
  await waitFor(() => expect(flow.posts).toHaveLength(1));
  view.rerender(settle(S02));
  await screen.findByRole("button", { name: "Changed since you settled it" });
  flow.hold?.release();
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("a summary page posts the source document's hash, not its summary file's", async () => {
  const page = conceptPageSchema.parse({
    ...structuredClone(summaryFixture),
    key: "demo/product/section_03",
    path: S03,
    feature: "demo",
    state: null,
    implemented_by: [],
    file_hash: "4b8d0e2f6a1c7395",
  });
  mount(<PageHeading page={page} />);
  fireEvent.click(await screen.findByRole("button", { name: "Mark settled" }));
  await waitFor(() => expect(flow.posts).toHaveLength(1));
  expect(flow.posts[0]!.get("hash")).toBe(HASH);
});

it("focus stays on the button through Committing… and Committed until it reads Settled", async () => {
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  expect(await screen.findByRole("button", { name: "Committing…" })).toBe(button);
  await waitFor(() => expect(document.activeElement).toBe(button));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    commitEnds();
    expect(screen.getByRole("button", { name: "Committed 0a1b2c3" })).toBe(button);
    expect(screen.getByRole("status").textContent).toBe("Committed 0a1b2c3");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(COMMITTED_NOTE_MS);
    });
  } finally {
    vi.useRealTimers();
  }
  expect(screen.getByRole("button", { name: "Settled" })).toBe(button);
  expect(document.activeElement).toBe(button);
});

it("focus stays on the button after a confirmed settle closes the popover", async () => {
  flow.settleAnswers = [{ status: 409, body: UNRESOLVED }];
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  const dialog = await screen.findByRole("dialog", { name: "Settle with open items?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Settle anyway" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(button));
  expect(flow.posts.map((params) => params.get("confirm"))).toEqual([null, "1"]);
});

it("Not yet closes the popover and returns focus to the Mark settled button", async () => {
  flow.settleAnswers = [{ status: 409, body: UNRESOLVED }];
  mount(settle(S03));
  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  const dialog = await screen.findByRole("dialog");
  fireEvent.click(within(dialog).getByRole("button", { name: "Not yet" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener));
  expect(flow.posts).toHaveLength(1);
});

it("Mark settled after Not yet asks the server again, unconfirmed, and confirms again", async () => {
  flow.settleAnswers = [
    { status: 409, body: UNRESOLVED },
    { status: 409, body: UNRESOLVED },
  ];
  mount(settle(S03));
  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  fireEvent.click(
    within(await screen.findByRole("dialog")).getByRole("button", { name: "Not yet" }),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  await quietPasses();
  fireEvent.click(opener);
  await screen.findByRole("dialog", { name: "Settle with open items?" });
  expect(flow.posts.map((params) => params.get("confirm"))).toEqual([null, null]);
});

it("Escape dismisses the confirmation and returns focus to the button", async () => {
  flow.settleAnswers = [{ status: 409, body: UNRESOLVED }];
  mount(settle(S03));
  const opener = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(opener);
  const dialog = await screen.findByRole("dialog");
  fireEvent.keyDown(dialog, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(opener));
  expect(flow.posts).toHaveLength(1);
});

it("a refusal releases the button at once", async () => {
  flow.settleAnswers = [{ status: 409, body: { error: "stale", message: STALE_MESSAGE } }];
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  await screen.findByRole("alert");
  expect(button.getAttribute("aria-busy")).toBeNull();
  expect(button.getAttribute("aria-disabled")).toBeNull();
});

it("Settle anyway shows the working words and posts once", async () => {
  flow.writes = false;
  flow.settleAnswers = [{ status: 409, body: UNRESOLVED }];
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  fireEvent.click(button);
  const dialog = await screen.findByRole("dialog", { name: "Settle with open items?" });
  const anyway = within(dialog).getByRole("button", { name: "Settle anyway" });
  fireEvent.click(anyway);
  fireEvent.click(anyway);
  await screen.findByRole("button", { name: "Settling…" });
  expect(flow.posts.map((params) => params.get("confirm"))).toEqual([null, "1"]);
});

it("a locked prop hides the controls whatever the file name says", async () => {
  mount(<SettleControl feature="demo" path={S03} hash={HASH} locked />);
  await screen.findByText("Draft");
  expect(screen.queryByRole("button", { name: "Mark settled" })).toBeNull();
});

it("a committed settle shows no notice", async () => {
  mount(settle(S03));
  fireEvent.click(await screen.findByRole("button", { name: "Mark settled" }));
  await screen.findByRole("button", { name: "Committing…" });
  commitEnds();
  await screen.findByRole("button", { name: "Committed 0a1b2c3" });
  expect(screen.queryByRole("alert")).toBeNull();
});

it("the late notice goes once the trace arrives", async () => {
  flow.writes = false;
  mount(settle(S03));
  const button = await screen.findByRole("button", { name: "Mark settled" });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    fireEvent.click(button);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTLE_WAIT_MS / 2);
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTLE_WAIT_MS);
    });
  } finally {
    vi.useRealTimers();
  }
  expect((await screen.findByRole("alert")).textContent).toBe(LATE_NOTICE);
  publishSettled();
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  expect(screen.getByRole("status").textContent).toBe("Committing…");
});
