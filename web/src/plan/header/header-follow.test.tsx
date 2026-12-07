import { act, cleanup, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { PlanHeader } from "@/plan/header/header";
import { followersAtom, followTargetAtom, handlePresenceList } from "@/plan/live/presence-atoms";
import { checklistAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

vi.mock("@/plan/header-extras", () => ({ HeaderExtras: () => null }));

const WIDE = "(min-width: 1024px)";
const FEATURE = "demo";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** A window whose width crosses the header's breakpoint when the test says so. */
function resizableWindow() {
  let wide = true;
  const listeners = new Set<() => void>();
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    matches: query === WIDE && wide,
    media: query,
    onchange: null,
    addEventListener: vi.fn((_type: string, listener: () => void) => {
      listeners.add(listener);
    }),
    removeEventListener: vi.fn((_type: string, listener: () => void) => {
      listeners.delete(listener);
    }),
    addListener() {},
    removeListener() {},
    dispatchEvent: () => false,
  }));
  return (next: boolean) => {
    wide = next;
    act(() => listeners.forEach((listener) => listener()));
  };
}

function person(id: string, name: string, slot: number) {
  return {
    person: id,
    name,
    slot,
    role: "editor" as const,
    sharing: false,
    claude: false,
    colour: { hue: slot * 40 },
    away: false,
    location: { kind: "page" as const, label: "Product overview" },
  };
}

function hostedHeader() {
  const resize = resizableWindow();
  const store = createStore();
  store.set(checklistAtom, checklistViewSchema.parse(checklistFixture.checklists[0]));
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfoFixture));
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[`/f/${FEATURE}`]}>
        <div data-loom-plan>
          <PlanHeader onOpenSettings={() => {}} onOpenHelp={() => {}} />
        </div>
      </MemoryRouter>
    </Provider>,
  );
  const frame = { type: "live_presence", feature: FEATURE } as const;
  act(() => {
    handlePresenceList(store, {
      ...frame,
      event: "presence_list",
      entries: [person("ada", "Ada", 1), person("bo", "Bo", 2), person("cy", "Cy", 3)],
    });
    handlePresenceList(store, { ...frame, event: "follow", target: "bo" });
    handlePresenceList(store, {
      ...frame,
      event: "following",
      followers: [{ person: "cy", name: "Cy" }],
    });
  });
  return { store, fake, resize };
}

const leaves = (sent: readonly { type: string; command?: string }[]) =>
  sent.filter((message) => message.type === "live_presence" && message.command === "leave");

/** Where the bar is drawn: the app bar's cluster or the narrow header's own row. */
const drawnIn = () =>
  screen
    .getByRole("group", { name: "Cy is following you" })
    .closest(".plan-people-row, .plan-header-controls");

it("test_follow_and_followers_survive_the_header_crossing_its_breakpoint", () => {
  const { store, fake, resize } = hostedHeader();
  expect(drawnIn()?.className).toContain("plan-header-controls");

  resize(false);
  expect(store.get(followTargetAtom)).toBe("bo");
  expect(store.get(followersAtom).count).toBe(1);
  expect(screen.getByText(/^Following/, { selector: "[role=status]" })).toBeTruthy();
  expect(drawnIn()?.className).toContain("plan-people-row");

  resize(true);
  expect(store.get(followTargetAtom)).toBe("bo");
  expect(store.get(followersAtom).count).toBe(1);
  expect(drawnIn()?.className).toContain("plan-header-controls");
  // Leaving the feature would end the follow on the server as well.
  expect(leaves(fake.sent)).toEqual([]);
});
