import { describe, expect, it, vi } from "vitest";

import fixture from "@/api/fixtures/statistics.json";
import { planStatsSchema } from "@/api/schema";
import { createStatisticsClient, globalStatsSchema, StatisticsError } from "@/api/statistics";

function answering(body: unknown, status = 200) {
  return vi.fn(async (_input: RequestInfo | URL, _init?: RequestInit) => {
    return new Response(JSON.stringify(body), { status });
  });
}

const record = {
  schema_version: 1,
  plan_id: "a b/c",
  plan_name: "Spaced",
  project: "alpha",
  started_at: "2026-11-03T22:00:00Z",
  ended_at: "2026-11-04T02:00:00Z",
  wall_secs: 14400,
  execution_secs: 9000,
  totals: { input: 1, cache_write: 2, cache_read: 3, output: 4 },
  stages: [],
  models: [],
};

describe("globalStatsSchema", () => {
  it("parses the wire fixture", () => {
    expect(globalStatsSchema.parse(fixture).plans.map((plan) => plan.project)).toEqual([
      null,
      "beta",
      "alpha",
    ]);
  });

  it("refuses a key the server does not send, at any depth", () => {
    const widened = structuredClone(fixture) as unknown as {
      plans: { stages: Record<string, unknown>[] }[];
    };
    widened.plans[0].stages[0].surprise = 1;

    expect(globalStatsSchema.safeParse(widened).success).toBe(false);
  });
});

describe("planStatsSchema", () => {
  it("accepts a record with a project and one without", () => {
    const { project: _, ...unlabelled } = record;

    expect(planStatsSchema.safeParse(record).success).toBe(true);
    expect(planStatsSchema.safeParse(unlabelled).success).toBe(true);
  });
});

describe("createStatisticsClient", () => {
  it("loads the dataset without the HTTP cache", async () => {
    const fetchSpy = answering(fixture);

    const data = await createStatisticsClient({ fetch: fetchSpy }).load();

    expect(data.plans).toHaveLength(3);
    expect(fetchSpy.mock.calls[0]).toEqual(["/api/statistics", { cache: "no-store" }]);
  });

  it("surfaces a 401 as a StatisticsError carrying the status", async () => {
    const client = createStatisticsClient({ fetch: answering({ error: "no cookie" }, 401) });

    const failure = await client.load().catch((error: unknown) => error);

    expect(failure).toBeInstanceOf(StatisticsError);
    expect((failure as StatisticsError).status).toBe(401);
  });

  it("names the first failing path of a malformed answer", async () => {
    const client = createStatisticsClient({
      fetch: answering({ ...fixture, truncated: "no" }),
    });

    await expect(client.load()).rejects.toThrow(/truncated/);
  });

  it("requests a plan under its encoded id", async () => {
    const fetchSpy = answering(record);

    const plan = await createStatisticsClient({ fetch: fetchSpy }).plan("a b/c");

    expect(plan.plan_name).toBe("Spaced");
    expect(fetchSpy.mock.calls[0][0]).toBe("/api/statistics/plans/a%20b%2Fc");
  });
});
