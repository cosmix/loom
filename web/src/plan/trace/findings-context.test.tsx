import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { useLedgerWrite } from "./findings-context";

beforeEach(() => {
  vi.stubGlobal("fetch", () => Promise.resolve(new Response("{}", { status: 404 })));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const saved = () =>
  Promise.resolve({
    ok: true,
    value: { result: "saved", hash: "sha256:after", validation: null },
  } as const);

it("takes the next change after one whose request threw, instead of staying busy", async () => {
  const { result } = renderHook(() => useLedgerWrite("atlas"));
  await expect(result.current.send(() => Promise.reject(new Error("offline")))).rejects.toThrow(
    "offline",
  );
  expect(await result.current.send(saved)).toBe(true);
  expect(result.current.failure).toBeNull();
});

it("refuses a second change while the first is still being sent", async () => {
  const { result } = renderHook(() => useLedgerWrite("atlas"));
  let finish: () => void = () => {};
  const held = new Promise<void>((resolve) => (finish = resolve));
  const first = result.current.send(async () => {
    await held;
    return saved();
  });
  expect(await result.current.send(saved)).toBe(false);
  finish();
  expect(await first).toBe(true);
});
