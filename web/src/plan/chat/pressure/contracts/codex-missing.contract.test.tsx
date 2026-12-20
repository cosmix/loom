import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hello from "@/plan/api/fixtures/hello.json";
import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import runFixture from "@/plan/api/fixtures/pressure-run.json";
import { pressureOptionsSchema, pressureRunSchema } from "@/plan/api/schema-pressure";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { authoringAtom, connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { PressureDialog } from "../pressure-dialog";
import { railRounds } from "../rail-model";
import { pressureProgress } from "../steps";
import { pressureOptionsAtom } from "../use-pressure";

const MISSING = "The codex CLI is not installed.";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function jsonReply(body: unknown) {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}

// Opening the dialog refetches the options: the stub answers with the same overridden options,
// or the refetch would put codex_missing back to the fixture's value.
async function mountWithOptions(raw: Record<string, unknown>) {
  vi.stubGlobal(
    "fetch",
    vi.fn<typeof fetch>(async (input) =>
      jsonReply(String(input).includes("/api/pressure/options") ? raw : runFixture),
    ),
  );
  const store = createStore();
  store.set(serverInfoAtom, { ...hello.server, read_only: [] });
  store.set(youAtom, hello.you);
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: 0 });
  store.set(pressureOptionsAtom, { ok: true, value: pressureOptionsSchema.parse(raw) });
  store.set(pressureDialogAtom, { open: true, plan: "doc/plans/PLAN-example.md" });
  initClient(store);
  render(
    <Provider store={store}>
      <MemoryRouter>
        <PressureDialog />
      </MemoryRouter>
    </Provider>,
  );
  await waitFor(() =>
    expect(screen.queryByRole("status", { name: "Loading pressure options" })).toBeNull(),
  );
}

// One top-level it() per contract carrying the whole contract name: vitest joins describe and it
// with " > ", so loom's space-joined -t filter would select nothing under a describe block.
it("a missing codex leaves the pressure dialog startable as a Claude-only run", async () => {
  const base = {
    ...optionsFixture,
    available: true,
    disabled_reason: null,
    agy_missing: "agy is not installed.",
  };
  await mountWithOptions({ ...base, codex_missing: MISSING });

  expect((await screen.findAllByText(/The codex CLI is not installed\./)).length).toBeGreaterThan(
    0,
  );
  expect((await screen.findAllByText(/Claude review only/)).length).toBeGreaterThan(0);
  const start = await screen.findByRole("button", { name: "Start pressure test" });
  expect(start.getAttribute("aria-disabled")).not.toBe("true");
  expect(start.hasAttribute("disabled")).toBe(false);

  cleanup();
  await mountWithOptions({ ...base, codex_missing: null });
  await screen.findByRole("button", { name: "Start pressure test" });
  expect(screen.queryAllByText(/Claude review only/)).toEqual([]);
});

it("a run view with a skipped address step parses", () => {
  const [pressure] = runFixture.steps;
  const skipped = { ...pressure, kind: "claude_address", state: "skipped", session_id: null };
  const run = { ...runFixture, steps: [pressure, skipped] };

  const parsed = pressureRunSchema.safeParse(run);
  expect(parsed.error).toBeUndefined();
  expect(parsed.success).toBe(true);

  const bogus = { ...run, steps: [pressure, { ...skipped, state: "bogus" }] };
  expect(pressureRunSchema.safeParse(bogus).success).toBe(false);
});

it("a Claude-only run counts one step a round and queues no Codex or address stop", () => {
  const base = pressureRunSchema.parse(runFixture);
  const review = {
    ...base.steps[0],
    round: 1,
    kind: "claude_pressure" as const,
    state: "done" as const,
  };
  const claudeOnly = { ...base, codex: false, rounds: 2, round: 1, ended: null, steps: [review] };

  expect(pressureProgress(claudeOnly)).toEqual({ done: 1, total: 2 });
  const first = railRounds(claudeOnly).find((entry) => entry.round === 1);
  if (first === undefined || first.shape === "ahead") throw new Error("round 1 is not open");
  expect(first.second).toBeNull();
  expect(first.address).toBeNull();

  const withCodex = { ...claudeOnly, codex: true };
  expect(pressureProgress(withCodex).total).toBe(6);
  const second = railRounds(withCodex).find((entry) => entry.round === 1);
  if (second === undefined || second.shape === "ahead") throw new Error("round 1 is not open");
  expect(second.second).toEqual({ round: 1, kind: "codex", state: "queued" });
  expect(second.address).toEqual({ round: 1, kind: "claude_address", state: "queued" });
});
