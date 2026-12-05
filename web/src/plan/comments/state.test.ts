import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";

import feature from "@/plan/api/fixtures/comments-feature.json";
import frames from "@/plan/api/fixtures/comments-frames.json";
import {
  commentsMessageSchema,
  commentsViewSchema,
  type CommentsMessage,
} from "@/plan/api/schema-comments";
import { connectionEpochAtom } from "@/plan/state/atoms";

import {
  applyCommentsMessageAtom,
  commentsByFeatureAtom,
  loadCommentsAtom,
  threadsForDocument,
} from "./state";

const alpha = commentsViewSchema.parse(feature);
const [thread] = alpha.threads;
const [gone, counts] = frames.map((frame) => commentsMessageSchema.parse(frame));
const threadPushed: CommentsMessage = {
  type: "comments",
  event: "thread",
  feature: "alpha",
  thread,
};

afterEach(() => vi.unstubAllGlobals());

it("test_apply_frames_updates_only_their_feature_and_indexes_multi_anchor_threads_once", () => {
  const store = createStore();
  store.set(applyCommentsMessageAtom, threadPushed);
  store.set(applyCommentsMessageAtom, {
    ...threadPushed,
    feature: "beta",
    thread: { ...thread, feature: "beta" },
  });
  const state = store.get(commentsByFeatureAtom);
  const threads = Array.from(state.get("alpha")!.threads.values());
  expect(threadsForDocument(threads, "product/alpha/section_02.md")).toEqual([thread]);
  store.set(applyCommentsMessageAtom, gone);
  expect(store.get(commentsByFeatureAtom).get("alpha")?.threads.size).toBe(0);
  expect(store.get(commentsByFeatureAtom).get("beta")?.threads.size).toBe(1);
});

it("test_load_comments_preserves_pushes_that_arrive_during_the_read", async () => {
  let respond!: (response: Response) => void;
  const fetch = vi.fn(
    () =>
      new Promise<Response>((resolve) => {
        respond = resolve;
      }),
  );
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  const load = store.set(loadCommentsAtom, "alpha");
  void store.set(loadCommentsAtom, "alpha");
  expect(fetch).toHaveBeenCalledTimes(1);

  const fresh = { ...thread, id: "thread-2" };
  store.set(applyCommentsMessageAtom, gone);
  store.set(applyCommentsMessageAtom, { ...threadPushed, thread: fresh });
  store.set(applyCommentsMessageAtom, counts);
  respond(Response.json(alpha));
  await load;

  const state = store.get(commentsByFeatureAtom).get("alpha");
  expect(Array.from(state?.threads.values() ?? [])).toEqual([fresh]);
  expect(state?.counts.size).toBe(0);
});

it("test_reload_comments_after_socket_reconnect_replaces_old_counts", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(Response.json(alpha))
    .mockResolvedValueOnce(Response.json({ threads: [], counts: [] }));
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  await store.set(loadCommentsAtom, "alpha");
  expect(store.get(commentsByFeatureAtom).get("alpha")?.counts.get(thread.doc_path)).toBe(1);

  store.set(connectionEpochAtom, 1);
  await store.set(loadCommentsAtom, "alpha");
  expect(store.get(commentsByFeatureAtom).get("alpha")?.counts.size).toBe(0);
  expect(store.get(commentsByFeatureAtom).get("alpha")?.threads.size).toBe(0);
});
