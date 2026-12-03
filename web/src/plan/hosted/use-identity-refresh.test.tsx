import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { signedOutAtom, unauthorizedAtom } from "@/plan/state/atoms";

import {
  desktopMedia,
  hostedInfo,
  renderShell,
  soloInfo,
  storeWithServer,
} from "./hosted-core-contracts-kit";

const INTERVAL = 120_000;

beforeEach(() => {
  vi.useFakeTimers();
  desktopMedia();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function mount(reply: () => Response | Promise<Response>, info = hostedInfo()) {
  const fetchMock = vi.fn(async (path: string, _init?: RequestInit) => {
    return path === "/api/me" ? reply() : new Response(null, { status: 404 });
  });
  vi.stubGlobal("fetch", fetchMock);
  const store = storeWithServer(info);
  renderShell(store, "/f/alpha");
  return { store, fetchMock };
}

async function advance(ms: number) {
  await act(async () => vi.advanceTimersByTimeAsync(ms));
}

it.each([
  ["401", () => new Response(null, { status: 401 })],
  [
    "opaque redirect",
    () => Object.defineProperty(new Response(), "type", { value: "opaqueredirect" }),
  ],
] as const)("test_refresh_replaces_the_shell_on_%s", async (_kind, reply) => {
  const { store, fetchMock } = mount(reply);

  await advance(INTERVAL - 1);
  expect(fetchMock.mock.calls.some(([path]) => path === "/api/me")).toBe(false);
  expect(screen.getByText("page of feature alpha")).toBeTruthy();
  await advance(1);

  expect(fetchMock).toHaveBeenCalledWith("/api/me", { redirect: "manual" });
  expect(store.get(signedOutAtom)).toBe(true);
  expect(store.get(unauthorizedAtom)).toBe(false);
  expect(screen.queryByText("page of feature alpha")).toBeNull();
  expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
  const heading = screen.getByRole("heading", { name: "You are not signed in." });
  expect(document.activeElement).toBe(heading);
  const origin = window.location.origin;
  const link = screen.getByRole("link", { name: `Open ${origin} to sign in.` });
  expect(link.getAttribute("href")).toBe(origin);

  act(() => store.set(unauthorizedAtom, true));
  expect(heading.isConnected).toBe(true);

  await advance(INTERVAL);
  expect(fetchMock.mock.calls.filter(([path]) => path === "/api/me")).toHaveLength(1);
});

it("test_refresh_retries_after_proxy_and_network_failures", async () => {
  const reply = vi
    .fn()
    .mockResolvedValueOnce(new Response("<h1>Bad gateway</h1>", { status: 502 }))
    .mockRejectedValueOnce(new TypeError("Failed to fetch"))
    .mockResolvedValueOnce(new Response("<h1>Proxy response</h1>"));
  const { store } = mount(reply);

  for (const tick of [1, 2, 3]) {
    await advance(INTERVAL);
    expect(reply).toHaveBeenCalledTimes(tick);
    expect(screen.getByText("page of feature alpha")).toBeTruthy();
    expect(store.get(signedOutAtom)).toBe(false);
  }
});

it.each([
  ["solo", soloInfo()],
  ["open planner", hostedInfo({ hosted: { open: true, needs_nickname: false, may_create: true } })],
] as const)("test_skips_identity_refresh_in_%s", async (_mode, info) => {
  const reply = vi.fn(() => new Response(null, { status: 401 }));
  mount(reply, info);
  await advance(2 * INTERVAL);
  expect(reply).not.toHaveBeenCalled();
});
