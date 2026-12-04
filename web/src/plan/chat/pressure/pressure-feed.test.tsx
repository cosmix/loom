import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hello from "@/plan/api/fixtures/hello.json";
import type { ChatSnapshot, SessionView } from "@/plan/api/schema-chat";
import type { PressureRunView } from "@/plan/api/schema-pressure";
import { authoringAtom, connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { answerPermission } from "../commands";
import { snapshotAtom } from "../model";
import { fixture, item, turn } from "../transcript-test-kit";
import { PressureFeed } from "./pressure-feed";
import { railRun, railStep } from "./pressure-test-harness";
import { StopRunButton } from "./stop-run";
import { pressureRunWaitingAtom } from "./use-pressure";

vi.mock("../commands", async (original) => ({
  ...(await original<typeof import("../commands")>()),
  answerPermission: vi.fn(async () => ({ ok: true })),
}));

const confirmText =
  "Stop the pressure test? The plan keeps the edits made so far, and no record is written.";
const running = () =>
  railRun([railStep(1, "claude_pressure", "running"), railStep(1, "codex", "running")]);
const sessionOf = (run: PressureRunView, state: SessionView["state"] = "working"): SessionView => ({
  ...fixture.session!,
  id: run.steps[0]?.session_id ?? "session-1",
  kind: "pressure",
  state,
});

function setupStore({ holder = true, readOnly = false } = {}) {
  const blocked = { what: "sandbox" as const, message: "No sandbox", fix: "Install one" };
  const store = createStore();
  store.set(serverInfoAtom, { ...hello.server, read_only: readOnly ? [blocked] : [] });
  store.set(youAtom, holder ? hello.you : { public_id: "viewer", name: "Viewer" });
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: 4000 });
  initClient(store);
  return store;
}

function mount(run = running(), store = setupStore(), snapshot: Partial<ChatSnapshot> = {}) {
  const session = sessionOf(run);
  store.set(snapshotAtom, {
    ...fixture,
    session,
    previous: null,
    queue: [],
    turns: [],
    ...snapshot,
  });
  const view = render(
    <Provider store={store}>
      <MemoryRouter>
        <StopRunButton run={run} />
        <PressureFeed run={run} session={session} />
      </MemoryRouter>
    </Provider>,
  );
  return { ...view, store };
}

const pendingPermission = () =>
  item("permission", {
    id: "permission-1",
    request_id: "request-1",
    tool: "Bash",
    status: "pending",
  });
const reply = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
const feed = () => screen.getByRole("region", { name: "Pressure test run" });

beforeEach(() => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => reply({ stopping: true })),
  );
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("is one focusable scrolling region holding the rail, and no transcript log", () => {
  const { container } = mount();

  expect(feed().tabIndex).toBe(0);
  expect(feed().querySelector("[data-pressure-timeline]")).not.toBeNull();
  expect(feed().parentElement?.className).toBe("pressure-feed-frame");
  expect(container.querySelector("[role=log], .chat-transcript")).toBeNull();
  // The clocks tick inside it: it is no live region.
  expect(feed().hasAttribute("aria-live")).toBe(false);
});

it("confirms Stop and posts to the whole-run endpoint", async () => {
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
  mount();

  fireEvent.click(screen.getByRole("button", { name: "Stop" }));

  expect(confirm).toHaveBeenCalledWith(confirmText);
  await waitFor(() =>
    expect(fetch).toHaveBeenCalledWith(
      "/api/pressure/stop",
      expect.objectContaining({ method: "POST" }),
    ),
  );
});

it("draws Stop as the secondary pill, the tone on its square only", () => {
  mount();
  const stop = screen.getByRole("button", { name: "Stop" });

  expect(stop.getAttribute("data-look")).toBe("secondary");
  expect(stop.getAttribute("data-shape")).toBe("pill");
  expect(stop.querySelector("svg")?.getAttribute("class")).toContain("text-(--tone-blocked)");
  expect(stop.className).not.toContain("tone");
});

it("sends no request when Stop is declined", () => {
  vi.spyOn(window, "confirm").mockReturnValue(false);
  mount();

  fireEvent.click(screen.getByRole("button", { name: "Stop" }));

  expect(fetch).not.toHaveBeenCalled();
});

it("ignores a second Stop while the first is pending and after the server took it", async () => {
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
  let answer!: (response: Response) => void;
  vi.mocked(fetch).mockReturnValue(new Promise((resolve) => (answer = resolve)));
  mount();

  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  const stopping = await screen.findByRole("button", { name: "Stopping…" });
  fireEvent.click(stopping);
  answer(reply({ stopping: true }));
  await waitFor(() => expect(stopping.getAttribute("aria-busy")).toBe("true"));
  fireEvent.click(stopping);

  expect(confirm).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledTimes(1);
});

it("says why a Stop was refused at the feed's foot and offers Stop again", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  vi.mocked(fetch).mockResolvedValue(reply({ error: "The run already ended <b>now</b>" }, 409));
  const { container } = mount();

  fireEvent.click(screen.getByRole("button", { name: "Stop" }));

  const alert = await screen.findByRole("alert");
  expect(feed().contains(alert)).toBe(true);
  expect(alert.textContent).toContain("The run already ended <b>now</b>");
  expect(container.querySelector("b")).toBeNull();
  expect(screen.getByRole("button", { name: "Stop" }).hasAttribute("aria-busy")).toBe(false);
});

it("drops a refused Stop's reason once the run ends by itself", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  vi.mocked(fetch).mockResolvedValue(reply({ error: "Not now" }, 409));
  const run = running();
  const { rerender, store } = mount(run);
  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  await screen.findByRole("alert");

  const ended = {
    ...run,
    ended: { kind: "recorded" as const, by: null, step: null, reason: null, line: null },
  };
  rerender(
    <Provider store={store}>
      <MemoryRouter>
        <StopRunButton run={ended} />
        <PressureFeed run={ended} session={sessionOf(ended)} />
      </MemoryRouter>
    </Provider>,
  );

  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

it.each([
  ["a browser that does not hold authoring", { holder: false }, running()],
  ["a read-only server", { readOnly: true }, running()],
  [
    "an ended run",
    {},
    railRun([], { ended: { kind: "stopped", by: "Ada", step: null, reason: null, line: null } }),
  ],
])("offers no Stop to %s", (_, who, run) => {
  mount(run, setupStore(who));
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
});

it("says it is waiting after a reconnect until the run's next update", () => {
  const store = setupStore();
  store.set(pressureRunWaitingAtom, true);
  mount(running(), store);

  const note = within(feed()).getByText("Reconnected; waiting for the run's next update");
  expect(note.getAttribute("role")).toBe("status");
  expect(feed().querySelector("[data-pressure-timeline]")?.contains(note)).toBe(false);
});

it("raises a running step's decision inside that step, with its keys", async () => {
  mount(running(), setupStore(), { turns: [turn([pendingPermission()])] });

  const step = screen.getByRole("group", { name: "Round 1 /pressure" });
  const card = within(step)
    .getByRole("button", { name: /Allow/ })
    .closest<HTMLElement>("[tabindex]")!;
  expect(within(feed()).getAllByRole("button", { name: /Allow/ })).toHaveLength(1);

  fireEvent.keyDown(card, { key: "y" });
  await waitFor(() =>
    expect(answerPermission).toHaveBeenCalledWith(expect.anything(), "request-1", true, null),
  );

  fireEvent.keyDown(card, { key: "n" });
  expect(await within(step).findByLabelText("Deny note")).toBeTruthy();
});

it("still raises a decision no running step owns, once, under the rail", () => {
  const run = railRun([railStep(1, "claude_pressure", "done"), railStep(1, "codex", "running")]);
  mount(run, setupStore(), { turns: [turn([pendingPermission()])] });

  const allow = within(feed()).getAllByRole("button", { name: /Allow/ });
  expect(allow).toHaveLength(1);
  expect(feed().querySelector("[data-pressure-timeline]")?.contains(allow[0]!)).toBe(false);
});

it("shows what the holder wrote to a running step and its answer, not the opening prompt", () => {
  const items = [
    item("user", { id: "u-open", text: "/pressure doc/plans/PLAN-example.md", origin: "offer" }),
    item("text", { id: "a-before", markdown: "Reading the plan." }),
    item("user", { id: "u-holder", text: "Check the reconnect path first.", origin: null }),
    item("text", { id: "a-after", markdown: "Leading with the reconnect path." }),
  ];
  mount(running(), setupStore(), { turns: [turn(items)] });

  const step = screen.getByRole("group", { name: "Round 1 /pressure" });
  expect(within(step).getByText("Check the reconnect path first.")).toBeTruthy();
  expect(within(step).getByText("Leading with the reconnect path.")).toBeTruthy();
  // The feed is no live region, but the exchange with the step is one, and only it.
  const exchange = within(step).getByText("Check the reconnect path first.").closest("[aria-live]");
  expect(exchange?.getAttribute("aria-live")).toBe("polite");
  expect(exchange?.getAttribute("aria-relevant")).toBe("additions");
  expect(exchange?.contains(within(step).getByText("Leading with the reconnect path."))).toBe(true);
  expect(within(feed()).queryByText("Reading the plan.")).toBeNull();
  expect(within(feed()).queryByText(/\/pressure doc/)).toBeNull();
});
