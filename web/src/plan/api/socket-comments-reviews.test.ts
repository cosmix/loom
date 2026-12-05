import { createStore } from "jotai/vanilla";
import { expect, it, vi } from "vitest";

import { commentsByFeatureAtom } from "@/plan/comments/state";
import { applyReviewsMessageAtom } from "@/plan/reviews/state";
import { FakeWebSocket } from "@/test/fake-web-socket";

import feature from "./fixtures/comments-feature.json";
import frames from "./fixtures/comments-frames.json";
import server from "./fixtures/server-info-hosted.json";
import { connectPlanSocket } from "./socket";

it("test_socket_dispatches_comments_and_reviews_to_their_atoms", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json(server)),
  );
  FakeWebSocket.reset();
  const store = createStore();
  const set = vi.spyOn(store, "set");
  const handle = connectPlanSocket(store, {
    WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket,
  });
  try {
    await vi.waitFor(() => expect(FakeWebSocket.last).toBeDefined());
    const socket = FakeWebSocket.last!;
    socket.open();
    const [thread] = feature.threads;
    socket.receiveJson({ type: "comments", event: "thread", feature: thread.feature, thread });
    const snapshot = store.get(commentsByFeatureAtom).get(thread.feature);
    expect(snapshot?.threads.get(thread.id)).toEqual(thread);
    for (const frame of frames) socket.receiveJson(frame);
    expect(store.get(commentsByFeatureAtom).get(thread.feature)?.threads.size).toBe(0);

    const panel = {
      doc_key: thread.doc_key,
      doc_path: thread.doc_path,
      reviewers: [],
      open_threads: 0,
      settled: null,
    };
    const review = {
      type: "reviews",
      event: "panel",
      feature: thread.feature,
      doc_path: thread.doc_path,
      panel,
    };
    socket.receiveJson(review);
    expect(set).toHaveBeenCalledWith(applyReviewsMessageAtom, review);
  } finally {
    handle.dispose();
    set.mockRestore();
    vi.unstubAllGlobals();
  }
});
