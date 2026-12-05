import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, summaryCommentsSchema } from "@/plan/api/schema-comments";
import { applyCommentsMessageAtom } from "@/plan/comments/state";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { pageOf, sent, src } from "./reading-column-fixtures";
import { mount, replace } from "./reading-column-harness";

const pageKey = "overview/alpha/product";
const {
  threads: [thread],
} = commentsViewSchema.parse(fixture);
const orphan = {
  ...thread,
  id: "orphan",
  summary_id: pageKey,
  placement: "passage_removed" as const,
  anchors: thread.anchors.map((anchor) => ({
    ...anchor,
    placement: "passage_removed" as const,
    start: null,
    end: null,
  })),
};
const passages = thread.anchors.slice(0, 2).map(({ doc_path, quote, start, end }) => ({
  doc_path,
  quote,
  start: start!,
  end: end!,
}));
const first = sent("first", "First sentence.", [src(thread.doc_path, "intro")]);
const second = sent("second", "Second sentence.", [src(thread.doc_path, "intro")]);
const placement = summaryCommentsSchema.parse({
  summary_id: pageKey,
  by_sentence: { first: [thread.id], second: [thread.id] },
  not_in_summary: [orphan.id],
  passages: { first: passages.slice(0, 1), second: passages },
  threads: [thread, orphan],
});

function setup(role: FeatureRole | null = "commenter", width = 899) {
  let answer = placement;
  const fetch = vi.fn(async (input: string, init?: RequestInit) => {
    if (input === "/api/comments/thread" && init?.method === "POST")
      return Response.json({ thread });
    if (input.startsWith("/api/comments/summary?")) return Response.json(answer);
    return Response.json(fixture);
  });
  vi.stubGlobal("fetch", fetch);
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(min-width: 900px)" && width >= 900,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  }));
  const reading = mount(pageKey, pageOf(pageKey, [first, second], { path: null }));
  if (role !== null) {
    act(() => {
      reading.store.set(featureRolesAtom, new Map([["alpha", role]]));
      reading.store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
    });
  }
  return {
    ...reading,
    fetch,
    publishPlacement: (next: typeof placement) => {
      answer = next;
    },
  };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_count_distinct_threads_across_overview_fragment_and_open_beside_it", async () => {
  const { fetch } = setup("viewer", 900);
  const marker = await screen.findByRole("button", { name: /^1 open thread · First sentence/ });
  expect(marker.textContent).toBe("1");
  expect(screen.queryByRole("button", { name: /^Comment ·/ })).toBeNull();
  fireEvent.click(marker);
  const popup = await screen.findByRole("dialog", { name: /^1 open thread/ });
  expect(within(popup).getAllByRole("article", { name: "Comment thread" })).toHaveLength(1);
  expect(within(popup).getByText("Can you clarify this, @Bo?")).toBeTruthy();
  fireEvent.click(within(popup).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(document.activeElement).toBe(marker));
  expect(fetch).toHaveBeenCalledWith(
    "/api/comments/summary?feature=alpha&summary=overview%2Falpha%2Fproduct",
    expect.anything(),
  );
});

it("test_open_uncited_threads_in_not_in_the_summary", async () => {
  setup();
  fireEvent.click(await screen.findByRole("button", { name: "Not in the summary" }));
  const sheet = await screen.findByRole("dialog", { name: "Comments" });
  expect(within(sheet).getByText("Passage removed")).toBeTruthy();
  expect(within(sheet).getByText("🥁")).toBeTruthy();
});

it("test_post_selected_fragment_member_on_all_cited_passages", async () => {
  const { column, fetch } = setup();
  const comment = await screen.findByRole("button", { name: /^Comment ·/ });
  const selected = within(column).getByText(second.text);
  const range = document.createRange();
  range.setStart(selected.firstChild!, 0);
  range.setEnd(selected.firstChild!, 6);
  window.getSelection()!.addRange(range);
  fireEvent.click(comment);
  window.getSelection()!.removeAllRanges();

  const sheet = await screen.findByRole("dialog", { name: "Comments" });
  expect(within(sheet).getByText(second.text)).toBeTruthy();
  fireEvent.click(within(sheet).getByRole("button", { name: "All passages" }));
  const body = within(sheet).getByLabelText("Comment on sentence");
  expect(document.activeElement).toBe(body);
  fireEvent.change(body, { target: { value: "Please clarify." } });
  fireEvent.click(within(sheet).getByRole("button", { name: "Post comment" }));
  const post = fetch.mock.calls.find(([url]) => url === "/api/comments/thread");
  expect(JSON.parse(String(post?.[1]?.body))).toEqual({
    feature: "alpha",
    doc_path: passages[0]!.doc_path,
    kind: "passage",
    anchors: passages,
    summary_id: pageKey,
    summary_quote: second.text,
    body: "Please clarify.",
  });
  await waitFor(() => expect(document.activeElement).toBe(comment));
  expect(screen.getByText("Comment posted")).toBeTruthy();
});

it("test_refresh_placement_after_push_and_summary_rebuild", async () => {
  const { store, fetch, publishPlacement } = setup();
  await screen.findByRole("button", { name: /^1 open thread/ });
  publishPlacement({ ...placement, by_sentence: {}, threads: [orphan] });
  act(() =>
    store.set(applyCommentsMessageAtom, {
      type: "comments",
      event: "thread_gone",
      feature: "alpha",
      id: thread.id,
    }),
  );
  await waitFor(() => expect(screen.queryByRole("button", { name: /^1 open thread/ })).toBeNull());

  const rebuilt = sent("rebuilt", "Rebuilt wording.", [src(thread.doc_path, "intro")]);
  publishPlacement({ ...placement, by_sentence: { rebuilt: [thread.id] } });
  replace(store, pageKey, pageOf(pageKey, [rebuilt], { path: null }));
  expect(
    await screen.findByRole("button", { name: /^1 open thread · Rebuilt wording/ }),
  ).toBeTruthy();
  expect(fetch).toHaveBeenCalledTimes(3);
});

it("test_skip_summary_comment_controls_and_reads_in_solo", () => {
  const { fetch } = setup(null);
  expect(screen.getByText(first.text)).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: /^Comment ·|open thread|Not in the summary/ }),
  ).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});
