import { act } from "@testing-library/react";
import { vi } from "vitest";

import { socketCommandSchema, type ClientMessage, type PlanMessage } from "@/plan/api/schema";
import type { connectPlanSocket } from "@/plan/api/socket";

type Frame = PlanMessage | { type: string };
type Handler = (frame: Frame) => void;

export function fakePlanSocket({
  sendResult = true,
}: {
  sendResult?: boolean | (() => boolean);
} = {}) {
  const handlers = new Map<string, Set<Handler>>();
  const binaryHandlers = new Set<(frame: ArrayBuffer) => void>();
  const resyncHandlers = new Set<() => void>();
  const sent: ClientMessage[] = [];
  const sendBinary = vi.fn((_bytes: Uint8Array) =>
    typeof sendResult === "function" ? sendResult() : sendResult,
  );
  const send = vi.fn((message: ClientMessage) => {
    sent.push(socketCommandSchema.parse(message));
    return typeof sendResult === "function" ? sendResult() : sendResult;
  });
  const socket: ReturnType<typeof connectPlanSocket> = {
    send,
    sendBinary,
    subscribe(type, handler) {
      const subscribers = handlers.get(type) ?? new Set<Handler>();
      handlers.set(type, subscribers);
      // The subscription key limits delivery to frames with this type.
      const listener = handler as Handler;
      subscribers.add(listener);
      return () => {
        subscribers.delete(listener);
      };
    },
    onBinary(handler) {
      binaryHandlers.add(handler);
      return () => {
        binaryHandlers.delete(handler);
      };
    },
    onResync(handler) {
      resyncHandlers.add(handler);
      return () => {
        resyncHandlers.delete(handler);
      };
    },
    dispose: vi.fn(() => {
      handlers.clear();
      binaryHandlers.clear();
      resyncHandlers.clear();
    }),
  };
  return {
    socket,
    send,
    sendBinary,
    sent,
    receive(frame: Frame): void {
      const subscribers = [...(handlers.get(frame.type) ?? [])];
      act(() => subscribers.forEach((handler) => handler(frame)));
    },
    receiveBinary(frame: ArrayBuffer): void {
      const subscribers = [...binaryHandlers];
      act(() => subscribers.forEach((handler) => handler(frame)));
    },
    resync(): void {
      const subscribers = [...resyncHandlers];
      act(() => subscribers.forEach((handler) => handler()));
    },
    count: (type: string) => handlers.get(type)?.size ?? 0,
    resyncCount: () => resyncHandlers.size,
  };
}
