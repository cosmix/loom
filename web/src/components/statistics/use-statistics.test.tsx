import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { GlobalStats, StatisticsClient } from "@/api/statistics";
import { snapshotAtom } from "@/state/atoms";

import { useStatistics } from "./use-statistics";

const first = { generated_at: "first" } as unknown as GlobalStats;

function setup(load: StatisticsClient["load"]) {
  const store = createStore();
  const client = { load, plan: vi.fn() } as unknown as StatisticsClient;
  const wrapper = ({ children }: { children: ReactNode }) => (
    <Provider store={store}>{children}</Provider>
  );
  const hook = renderHook(() => useStatistics(client), { wrapper });
  return { store, hook };
}

function finish(store: ReturnType<typeof createStore>, plan: string) {
  act(() => {
    store.set(snapshotAtom, { status: { plan_stats: { plan_id: plan } } } as never);
  });
}

afterEach(cleanup);

describe("useStatistics", () => {
  it("keeps the last good data when a reload fails", async () => {
    const load = vi.fn().mockResolvedValueOnce(first).mockRejectedValue(new Error("offline"));
    const { hook } = setup(load);
    expect(hook.result.current.status).toBe("loading");
    await waitFor(() => expect(hook.result.current.status).toBe("ready"));
    expect(hook.result.current.readAt).toBeInstanceOf(Date);

    act(() => hook.result.current.reload());

    await waitFor(() => expect(hook.result.current.status).toBe("error"));
    expect(hook.result.current.data).toBe(first);
    expect(hook.result.current.error?.message).toBe("offline");
  });

  it("reads once more when a finished plan's record appears, and only then", async () => {
    const load = vi.fn().mockResolvedValue(first);
    const { store, hook } = setup(load);
    await waitFor(() => expect(hook.result.current.status).toBe("ready"));
    expect(load).toHaveBeenCalledTimes(1);

    finish(store, "a");
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2));
    finish(store, "a");
    await waitFor(() => expect(hook.result.current.status).toBe("ready"));
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("aborts the read when the page goes away", () => {
    const load = vi.fn((_signal?: AbortSignal) => new Promise<GlobalStats>(() => {}));
    const { hook } = setup(load);
    hook.unmount();
    expect(load.mock.calls[0]![0]!.aborted).toBe(true);
  });
});
