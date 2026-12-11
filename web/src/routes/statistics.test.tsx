import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import snapshotFixture from "@/api/fixtures/snapshot.json";
import statisticsFixture from "@/api/fixtures/statistics.json";
import { snapshotSchema } from "@/api/schema";
import { routes } from "@/router";
import { applySnapshot } from "@/state/apply";

const snapshot = snapshotSchema.parse(snapshotFixture);

/// Epoch seconds of a local wall-clock time in November 2026.
function local(day: number, hour: number): number {
  return new Date(2026, 10, day, hour).getTime() / 1000;
}

/// The fixture with its hours moved to local wall-clock times, so days and weekdays hold in
/// every time zone: Gamma on Saturday the 7th, Beta on Wednesday the 4th, Alpha on Tuesday
/// the 3rd.
function archive() {
  const data = structuredClone(statisticsFixture);
  const [gamma, beta, alpha] = data.plans;
  gamma.stages[0].hours[0][0] = local(7, 12);
  gamma.stages[0].hours[1][0] = local(7, 13);
  beta.stages[0].hours[0][0] = local(4, 10);
  alpha.stages[0].hours.forEach((entry, i) => {
    entry[0] = local(3, 10 + i);
  });
  alpha.stages[1].hours[0][0] = local(3, 12);
  return data;
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8" },
  });
}

function serve(body: unknown, status = 200) {
  const fetchSpy = vi.fn(async (input: RequestInfo | URL) =>
    String(input).endsWith("/api/statistics")
      ? json(body, status)
      : json({ error: "not found" }, 404),
  );
  vi.stubGlobal("fetch", fetchSpy);
  return fetchSpy;
}

function renderAt(path: string) {
  const store = createStore();
  applySnapshot(store, snapshot);
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  const query = () => new URLSearchParams(router.state.location.search);
  return { router, query };
}

// The first render reads the whole archive; under the full suite's load it can outlast the
// default 1s wait, so the wait is longer.
const coverage = (plans: string, hours: string) =>
  screen.findByText(new RegExp(`^${plans} active across ${hours} in this selection`), undefined, {
    timeout: 5000,
  });

const dates = () => within(screen.getByRole("group", { name: "Date shortcuts" }));

// The router loads the page on first visit. Loading it inside the first test lets a busy
// machine spend that test's 1 s `findBy` budget on module transforms, so load it here.
beforeAll(async () => {
  await import("@/routes/statistics");
}, 30_000);

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 10, 11, 12));
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("statistics page", () => {
  it("counts the plans, and a date preset changes the URL and the count", async () => {
    serve(archive());
    const { query } = renderAt("/statistics");
    expect(await coverage("3 plans", "6 hours")).toBeTruthy();

    fireEvent.click(dates().getByRole("button", { name: "7 days" }));

    expect(await coverage("1 plan", "2 hours")).toBeTruthy();
    expect(query().get("range")).toBe("7");
  });

  it("a weekday filter from the URL reads back on the line, and its button drops it", async () => {
    serve(archive());
    const { query } = renderAt("/statistics?dow=0-4");
    expect(await coverage("2 plans", "4 hours")).toBeTruthy();
    const line = within(screen.getByRole("region", { name: "Current selection" }));
    expect(line.getByText("Mon–Fri")).toBeTruthy();
    expect(query().get("dow")).toBe("0-4");

    fireEvent.click(line.getByRole("button", { name: "Remove filter: Mon–Fri" }));

    expect(await coverage("3 plans", "6 hours")).toBeTruthy();
    expect(query().has("dow")).toBe(false);
    expect(line.getByText("all week")).toBeTruthy();
  });

  it("explicit dates show those days alone, with no preset pressed", async () => {
    serve(archive());
    renderAt("/statistics?from=2026-11-03&to=2026-11-03");
    expect(await coverage("1 plan", "3 hours")).toBeTruthy();

    const pressed = dates()
      .getAllByRole("button")
      .filter((button) => button.getAttribute("aria-pressed") === "true");
    expect(pressed).toEqual([]);
  });

  it("reset clears the selection and keeps unrelated parameters", async () => {
    serve(archive());
    const { query } = renderAt(
      "/statistics?from=2026-11-03&to=2026-11-04&dow=1&hours=10&unit=weighted",
    );
    await screen.findByRole("heading", { level: 2, name: "Statistics" });

    fireEvent.click(screen.getByRole("button", { name: "Reset selection" }));

    expect(await coverage("3 plans", "6 hours")).toBeTruthy();
    for (const key of ["from", "to", "dow", "hours"]) expect(query().has(key)).toBe(false);
    expect(query().get("unit")).toBe("weighted");
  });

  it("an unknown range renders the defaults", async () => {
    serve(archive());
    renderAt("/statistics?range=zzz");
    await coverage("3 plans", "6 hours");

    const preset = dates().getByRole("button", { name: "30 days" });
    expect(preset.getAttribute("aria-pressed")).toBe("true");
  });

  it("says so when the selection holds no activity, and keeps the controls", async () => {
    serve(archive());
    renderAt("/statistics?from=2026-10-01&to=2026-10-02");

    expect(await screen.findByText("No activity in this selection.")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Date shortcuts" })).toBeTruthy();
  });

  it("holds the three time views in the panel, and the card that held them is gone", async () => {
    serve(archive());
    renderAt("/statistics?dow=0-4");
    await coverage("2 plans", "4 hours");

    const panel = within(screen.getByRole("region", { name: "Choose the selection" }));
    expect(panel.getByRole("slider", { name: "First day" })).toBeTruthy();
    expect(panel.getByRole("group", { name: "Weekdays by fresh tokens" })).toBeTruthy();
    expect(panel.getByRole("group", { name: "Hours of the day by fresh tokens" })).toBeTruthy();
    expect(screen.queryByText("Pick the time you want to look at")).toBeNull();
    expect(screen.getAllByRole("group", { name: /^Weekdays/ })).toHaveLength(1);
    // One pair of date grips on the page: the measures strip has none of its own.
    expect(screen.getAllByRole("slider", { name: /^(First|Last) day\b/ })).toHaveLength(2);
  });

  it("a weekday bar of the panel changes the URL and the count", async () => {
    serve(archive());
    const { query } = renderAt("/statistics");
    await coverage("3 plans", "6 hours");

    fireEvent.click(screen.getByRole("button", { name: /^Saturday/ }));

    expect(await coverage("2 plans", "4 hours")).toBeTruthy();
    expect(query().get("dow")).toBe("0-4,6");
  });

  it("says so when the period before holds nothing, until the comparison is turned off", async () => {
    serve(archive());
    const { query } = renderAt("/statistics");
    await coverage("3 plans", "6 hours");
    const nothing = "No activity in the 30 days before, so there is nothing to compare.";
    expect(screen.getByText(nothing)).toBeTruthy();

    const toggle = screen.getByRole("button", { name: "Compare with the period before" });
    expect(toggle.getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(toggle);

    await waitFor(() => expect(screen.queryByText(nothing)).toBeNull());
    expect(query().get("compare")).toBe("0");
    expect(toggle.getAttribute("aria-pressed")).toBe("false");
  });

  it("names the period compared with, and each change says what it is against", async () => {
    serve(archive());
    renderAt("/statistics?range=7");
    await coverage("1 plan", "2 hours");

    expect(screen.getByText(/^Changes compare with the 7 days before, /)).toBeTruthy();
    expect(screen.queryByText(/so there is nothing to compare/)).toBeNull();
    const totals = within(screen.getByRole("group", { name: "Totals" }));
    expect(totals.getAllByText(/vs the 7 days before/).length).toBeGreaterThanOrEqual(5);
  });

  it("the all preset has no period before: the toggle is disabled and says why, once", async () => {
    serve(archive());
    renderAt("/statistics?range=all");
    await coverage("3 plans", "6 hours");

    const button = screen.getByRole("button", { name: "No period before All" });
    expect(button.hasAttribute("disabled")).toBe(true);
    expect(screen.queryByText(/no period before to compare with/)).toBeNull();
    expect(document.querySelector(".st-compare")).toBeNull();
  });

  it("keeps the head to Refresh: reset, compare and the rate card live in the panel", async () => {
    serve(archive());
    renderAt("/statistics");
    await coverage("3 plans", "6 hours");

    const head = document.querySelector<HTMLElement>(".st-head")!;
    expect(within(head).getByRole("button", { name: "Refresh" })).toBeTruthy();
    expect(within(head).queryByRole("button", { name: "Reset selection" })).toBeNull();
    expect(within(head).queryByRole("button", { name: /period before/ })).toBeNull();
    expect(within(head).queryByRole("button", { name: "Rate card" })).toBeNull();
    const panel = within(screen.getByRole("region", { name: "Choose the selection" }));
    for (const name of ["Compare with the period before", "Rate card", "Reset selection"]) {
      expect(panel.getByRole("button", { name })).toBeTruthy();
    }
  });

  it("choosing cost with no rates opens the rate card", async () => {
    serve(archive());
    const { query } = renderAt("/statistics");
    await coverage("3 plans", "6 hours");
    const toggle = screen.getByRole("button", { name: "Rate card" });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");

    fireEvent.click(screen.getByRole("button", { name: "Cost" }));

    await waitFor(() => expect(toggle.getAttribute("aria-expanded")).toBe("true"));
    expect(query().get("unit")).toBe("cost");
  });

  it("opening a plan adds a history entry that Back closes", async () => {
    serve(archive());
    const { router, query } = renderAt("/statistics");
    await coverage("3 plans", "6 hours");

    fireEvent.click(screen.getByRole("button", { name: "Alpha Fixture" }));
    await waitFor(() => expect(query().get("plan")).toBe("20261103T220000Z-alpha-91be"));
    await router.navigate(-1);

    await waitFor(() => expect(query().has("plan")).toBe(false));
    expect(router.state.location.pathname).toBe("/statistics");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("orders the sections from the selection down to the notes", async () => {
    serve(archive());
    renderAt("/statistics");
    await coverage("3 plans", "6 hours");

    const titles = screen.getAllByRole("heading", { level: 3 }).map((title) => title.textContent);
    const chart = titles.indexOf("Fresh tokens by day");
    // The measures strip leads, under the panel; the totals sit between it and the chart.
    expect(titles.slice(0, chart)).toEqual(["Five measures over the same dates"]);
    expect(titles.slice(chart)).toEqual([
      "Fresh tokens by day",
      "Day by day",
      "Agents working at the same time",
      "Model and effort",
      "Where stage time goes",
      "Weekday against hour",
      "Plan shape",
      "Subscription headroom",
      "Plans",
      "Planner upkeep",
    ]);
    const follows = (earlier: Element, later: Element) =>
      Boolean(earlier.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING);
    const totals = screen.getByRole("group", { name: "Totals" });
    expect(follows(screen.getByText("Five measures over the same dates"), totals)).toBe(true);
    expect(follows(totals, screen.getByText("Fresh tokens by day"))).toBe(true);
  });

  it("gives the new sections and the headroom the full width, the pairs half each", async () => {
    serve(archive());
    renderAt("/statistics");
    await coverage("3 plans", "6 hours");

    const section = (name: string) => screen.getByRole("region", { name });
    const page = section("Plans").parentElement!;
    for (const name of [
      "Agents working at the same time",
      "Model and effort",
      "Plan shape",
      "Subscription headroom",
    ]) {
      expect(section(name).parentElement).toBe(page);
    }
    const pair = section("Weekday against hour").parentElement!;
    expect(pair.className).toBe("st-two");
    expect(pair.parentElement).toBe(page);
    expect(pair.firstElementChild!.textContent).toContain("Where stage time goes");
    expect(section("Planner upkeep").parentElement!.className).toBe("st-two");
  });

  it("shows the empty state for an archive without plans", async () => {
    serve({ ...archive(), plans: [], quota: [], upkeep: [] });
    renderAt("/statistics");

    expect(await screen.findByText("No finished plans yet")).toBeTruthy();
    expect(screen.queryByRole("group", { name: "Totals" })).toBeNull();
  });

  it("shows a failed read and reads again on retry", async () => {
    const fetchSpy = serve({ error: "boom" }, 500);
    renderAt("/statistics");
    const retry = await screen.findByRole("button", { name: "Try again" });
    const before = fetchSpy.mock.calls.length;

    fireEvent.click(retry);

    await waitFor(() => expect(fetchSpy.mock.calls.length).toBe(before + 1));
  });

  it("marks statistics as the current view", async () => {
    serve(archive());
    renderAt("/statistics");

    const views = within(screen.getByRole("navigation", { name: "view" }));
    const link = views.getByRole("link", { name: /statistics/ });
    expect(link.getAttribute("aria-current")).toBe("page");
    await coverage("3 plans", "6 hours");
  });
});
