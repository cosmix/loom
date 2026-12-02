import { expect, it, vi } from "vitest";

import { fakePlanSocket } from "@/test/fake-plan-socket";

it("receives frames only on subscriptions for the matching type", () => {
  const fake = fakePlanSocket();
  const onPresence = vi.fn();
  const onStopping = vi.fn();
  fake.socket.subscribe("presence", onPresence);
  fake.socket.subscribe("server_stopping", onStopping);

  const frame = { type: "presence", entries: [] };
  fake.receive(frame);
  fake.receive({ type: "unhandled" });

  expect(onPresence).toHaveBeenCalledExactlyOnceWith(frame);
  expect(onStopping).not.toHaveBeenCalled();
});

it("delivers a frame to the subscribers present when delivery starts", () => {
  const fake = fakePlanSocket();
  const later = vi.fn();
  fake.socket.subscribe("server_stopping", () => {
    unsubscribe();
    fake.socket.subscribe("server_stopping", later);
  });
  const current = vi.fn();
  const unsubscribe = fake.socket.subscribe("server_stopping", current);

  fake.receive({ type: "server_stopping" });

  expect(current).toHaveBeenCalledOnce();
  expect(later).not.toHaveBeenCalled();
});

it("resyncs active subscribers and counts subscriptions as they change", () => {
  const fake = fakePlanSocket();
  const onResync = vi.fn();
  expect(fake.resyncCount()).toBe(0);

  const unsubscribe = fake.socket.onResync(onResync);
  expect(fake.resyncCount()).toBe(1);
  fake.resync();
  unsubscribe();
  expect(fake.resyncCount()).toBe(0);
  fake.resync();

  expect(onResync).toHaveBeenCalledOnce();
});

it("reads the send result from the live callback each time", () => {
  let open = false;
  const fake = fakePlanSocket({ sendResult: () => open });
  const frame = { type: "reading", path: null } as const;

  expect(fake.socket.send).toBe(fake.send);
  expect(fake.socket.send(frame)).toBe(false);
  open = true;
  expect(fake.socket.send(frame)).toBe(true);
  expect(fake.sent).toEqual([frame, frame]);
});

it("clears message and resync subscriptions on dispose", () => {
  const fake = fakePlanSocket();
  const onStopping = vi.fn();
  const onResync = vi.fn();
  fake.socket.subscribe("server_stopping", onStopping);
  fake.socket.onResync(onResync);

  fake.socket.dispose();
  fake.receive({ type: "server_stopping" });
  fake.resync();

  expect(fake.socket.dispose).toHaveBeenCalledOnce();
  expect(fake.count("server_stopping")).toBe(0);
  expect(fake.resyncCount()).toBe(0);
  expect(onStopping).not.toHaveBeenCalled();
  expect(onResync).not.toHaveBeenCalled();
});
