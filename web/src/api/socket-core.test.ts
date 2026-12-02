import { afterEach, describe, expect, it, vi } from "vitest";

import { backoffDelay, parseJson, resolveTransport } from "@/api/socket-core";
import { FakeWebSocket } from "@/test/fake-web-socket";

afterEach(() => vi.unstubAllGlobals());

describe("resolveTransport", () => {
  it.each([
    ["https:", "wss://example.test:7373/ws"],
    ["http:", "ws://example.test:7373/ws"],
  ])("builds the socket URL for %s", (protocol, url) => {
    const transport = resolveTransport({ location: { protocol, host: "example.test:7373" } });
    expect(transport.url("/ws")).toBe(url);
  });

  it("binds the default timers to globalThis", () => {
    const schedule = vi.fn(() => 1);
    const cancel = vi.fn();
    const every = vi.fn(() => 2);
    const stopEvery = vi.fn();
    vi.stubGlobal("setTimeout", schedule);
    vi.stubGlobal("clearTimeout", cancel);
    vi.stubGlobal("setInterval", every);
    vi.stubGlobal("clearInterval", stopEvery);

    const transport = resolveTransport({});
    transport.cancel(transport.schedule(vi.fn(), 1));
    transport.stopEvery(transport.every(vi.fn(), 1));

    expect(schedule.mock.contexts[0]).toBe(globalThis);
    expect(cancel.mock.contexts[0]).toBe(globalThis);
    expect(every.mock.contexts[0]).toBe(globalThis);
    expect(stopEvery.mock.contexts[0]).toBe(globalThis);
  });

  it("uses injected dependencies", () => {
    const deps = {
      WebSocket: FakeWebSocket as unknown as typeof WebSocket,
      setTimeout: globalThis.setTimeout,
      clearTimeout: globalThis.clearTimeout,
      setInterval: globalThis.setInterval,
      clearInterval: globalThis.clearInterval,
      now: () => 10,
    };
    const transport = resolveTransport(deps);
    expect(transport.Socket).toBe(deps.WebSocket);
    expect(transport.schedule).toBe(deps.setTimeout);
    expect(transport.cancel).toBe(deps.clearTimeout);
    expect(transport.every).toBe(deps.setInterval);
    expect(transport.stopEvery).toBe(deps.clearInterval);
    expect(transport.now()).toBe(10);
  });
});

it("clamps backoff delays at the last entry", () => {
  const table = [1000, 2000, 4000] as const;
  expect(backoffDelay(table, 0)).toBe(1000);
  expect(backoffDelay(table, 1)).toBe(2000);
  expect(backoffDelay(table, 2)).toBe(4000);
  expect(backoffDelay(table, 10)).toBe(4000);
});

describe("parseJson", () => {
  it("returns the parsed value for valid text", () => {
    expect(parseJson('{"ready":true}')).toEqual({ ok: true, value: { ready: true } });
  });

  it("returns the syntax error for invalid text", () => {
    expect(parseJson("{")).toEqual({ ok: false, error: expect.any(SyntaxError) });
  });

  it("returns an error when the input cannot be converted to text", () => {
    const error = new Error("cannot convert");
    const data = {
      toString() {
        throw error;
      },
    };
    expect(parseJson(data)).toEqual({ ok: false, error });
  });
});
