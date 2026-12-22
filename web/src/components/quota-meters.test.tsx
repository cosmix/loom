import { cleanup, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/snapshot.json";
import {
  snapshotSchema,
  type ProviderQuota,
  type QuotaLeft,
  type QuotaSnapshot,
} from "@/api/schema";
import { QuotaMeters } from "@/components/quota-meters";
import { TooltipProvider } from "@/components/ui/tooltip";
import { routes } from "@/router";
import { applySnapshot } from "@/state/apply";

const snapshot = snapshotSchema.parse(fixture);
// The fixture's generated_at, 2026-09-04T12:00:00Z: codex is 4 minutes old
// and the claude 5h window is 2h13m from its reset.
const NOW_SECS = 1788523200;

function renderMeters(quota: QuotaSnapshot, nowSecs = NOW_SECS) {
  return render(
    <TooltipProvider>
      <QuotaMeters snapshot={quota} nowSecs={nowSecs} />
    </TooltipProvider>,
  );
}

function renderAt(path: string) {
  const store = createStore();
  applySnapshot(store, snapshot);
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  return render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
}

function claudeQuota(): ProviderQuota {
  const quota = snapshot.status.quota.claude;
  if (quota === null) throw new Error("fixture has no claude quota");
  return quota;
}

function agyQuota(): ProviderQuota {
  const quota = snapshot.status.quota.agy;
  if (!quota) throw new Error("fixture has no agy quota");
  return quota;
}

function codexQuota(): ProviderQuota {
  const quota = snapshot.status.quota.codex;
  if (quota === null) throw new Error("fixture has no codex quota");
  return quota;
}

beforeAll(() => {
  // jsdom has no ResizeObserver; the shadcn ScrollArea asks for one on mount.
  if (!("ResizeObserver" in window)) {
    class ResizeObserverStub {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
    Object.defineProperty(window, "ResizeObserver", {
      value: ResizeObserverStub,
    });
  }
});

afterEach(cleanup);

describe("QuotaMeters", () => {
  it("renders all three providers, both slots each, from the fixture", () => {
    renderMeters(snapshot.status.quota);

    expect(screen.getByText("claude")).toBeTruthy();
    expect(screen.getByText("codex")).toBeTruthy();
    expect(screen.getByText("agy")).toBeTruthy();
    expect(screen.getByText("48%")).toBeTruthy();
    expect(screen.getByText("31%")).toBeTruthy();
    expect(screen.getByText("63%")).toBeTruthy();
    expect(screen.getAllByText("—")).toHaveLength(1);
    expect(screen.getAllByRole("img")).toHaveLength(6);
    expect(
      screen.getByRole("img", {
        name: "claude 5h window 48% used, resets in 2h13m",
      }),
    ).toBeTruthy();
    expect(
      screen.getByRole("img", {
        name: "agy 5h window 22% used, resets in 3h30m",
      }),
    ).toBeTruthy();
    expect(screen.getByRole("img", { name: "codex 5h window no reading" })).toBeTruthy();
    expect(screen.queryByText(/old/)).toBeNull();
  });

  it("uses the same striped track for missing windows and providers, preserving real zeroes", () => {
    const claude = structuredClone(claudeQuota());
    claude.windows = [{ kind: "five-hour", used_percent: 0, resets_at: null }];
    const { container } = renderMeters({ claude, codex: null });
    expect(container.querySelectorAll(".quota-ghost-bar")).toHaveLength(3);
    const missing = screen.getByRole("img", { name: "claude 7d window no reading" });
    expect(missing.querySelector(".quota-ghost-bar")).toBeTruthy();
    const zero = screen.getByRole("img", { name: "claude 5h window 0% used" });
    expect(zero.querySelector(".quota-bar")).toBeTruthy();
  });

  it("draws a ghost group for a provider with no reading and none for one with data", () => {
    renderMeters({ claude: claudeQuota(), codex: null });

    expect(screen.getByRole("img", { name: "Codex limits: no reading" })).toBeTruthy();
    expect(screen.queryByRole("img", { name: "Claude limits: no reading" })).toBeNull();
    expect(screen.getByRole("img", { name: /^claude 5h window 48% used/ })).toBeTruthy();
    expect(screen.queryByText("no reading")).toBeNull();
  });

  it("draws both ghost groups, each with a 5h and a 7d slot, when neither provider has data", () => {
    const { container } = renderMeters({ claude: null, codex: null });

    expect(screen.getByRole("img", { name: "Claude limits: no reading" })).toBeTruthy();
    expect(screen.getByRole("img", { name: "Codex limits: no reading" })).toBeTruthy();
    expect(container.querySelectorAll(".quota-ghost-bar")).toHaveLength(4);
    expect(screen.getAllByText("—")).toHaveLength(4);
  });

  it("marks a stale reading with its age", () => {
    renderMeters({
      claude: { ...claudeQuota(), observed_at: NOW_SECS - 700 },
      codex: null,
    });

    expect(screen.getByText(/11m old/)).toBeTruthy();
    expect(
      screen.getByRole("img", {
        name: "claude 5h window 48% used, resets in 2h13m, reading 11m old",
      }),
    ).toBeTruthy();
  });

  it("shows an agy poll error and a stale agy reading's age", () => {
    renderMeters({
      claude: null,
      codex: null,
      agy: {
        ...agyQuota(),
        error: "not signed in",
        observed_at: NOW_SECS - 700,
      },
    });

    expect(screen.queryByText(/not signed in/)).toBeNull();
    expect(screen.getByRole("img", { name: "agy quota error: not signed in" }).tabIndex).toBe(0);
    expect(screen.getByText(/11m old/)).toBeTruthy();
    expect(screen.queryByRole("img", { name: "Agy limits: no reading" })).toBeNull();
  });

  it("keeps the last good windows next to a poll error", () => {
    renderMeters({
      claude: null,
      codex: { ...codexQuota(), error: "rate limited" },
    });

    expect(screen.queryByText(/rate limited/)).toBeNull();
    expect(screen.getByRole("img", { name: "codex quota error: rate limited" })).toBeTruthy();
    expect(screen.getByText("63%")).toBeTruthy();
  });
});

describe("QuotaMeters time left", () => {
  function renderLeft(quotaLeft: QuotaLeft[]) {
    return render(
      <TooltipProvider>
        <QuotaMeters snapshot={snapshot.status.quota} quotaLeft={quotaLeft} nowSecs={NOW_SECS} />
      </TooltipProvider>,
    );
  }

  it("shows the time left after the reset text and in the gauge label", () => {
    renderLeft([{ provider: "claude", minutes_left: 127, lasts_to_reset: false }]);

    const text = screen.getByText("~2h07m left");
    expect(text.getAttribute("title")).toBe("At the last 30 min average");
    expect(
      screen.getByRole("img", {
        name: "claude 5h window 48% used, resets in 2h13m, ~2h07m left",
      }),
    ).toBeTruthy();
  });

  it("shows lasts to reset when usage is flat", () => {
    renderLeft([{ provider: "claude", minutes_left: null, lasts_to_reset: true }]);

    expect(screen.getByText("lasts to reset")).toBeTruthy();
  });

  it("shows nothing when there is no entry", () => {
    renderLeft([]);

    expect(screen.queryByText(/left$/)).toBeNull();
    expect(screen.queryByText("lasts to reset")).toBeNull();
  });
});

describe("footer", () => {
  it("shows only the meters on the ledger route", () => {
    renderAt("/");

    expect(screen.getByText("48%")).toBeTruthy();
    // The footer clocks against real time, so the fixture reading is stale
    // here and the label carries an age suffix; match the prefix only.
    const meter = screen.getByRole("img", {
      name: /^codex 5h window no reading/,
    });
    expect(meter).toBeTruthy();
    expect(meter.closest("footer")?.textContent).not.toContain("legend");
  });

  it("shows the meters on a stage route", () => {
    const [first] = snapshot.status.stages;
    if (first === undefined) throw new Error("fixture has no stages");
    renderAt(`/stages/${first.id}`);

    expect(screen.getByText("48%")).toBeTruthy();
    expect(screen.getByText("63%")).toBeTruthy();
  });
});
