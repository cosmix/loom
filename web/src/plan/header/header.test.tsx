import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { PlanHeader } from "@/plan/header/header";
import { nicknameDialogOpenAtom } from "@/plan/header/person-menu";
import { activeFeatureAtom, checklistAtom, serverInfoAtom } from "@/plan/state/atoms";

const NEXT_STEP = "Section 05 is the next product spec document to write.";
const OFFER_LABEL = checklistFixture.checklists[0]!.primary!.label;

// The real HeaderExtras draws the Chat button on every route that mounts a panel and hides it
// from 1280px; the stand-in keeps the route rule, which is what this file checks.
vi.mock("@/plan/header-extras", () => ({
  HeaderExtras: () => {
    const { pathname } = useLocation();
    return pathname === "/" || pathname === "/new" ? null : <button type="button">Chat</button>;
  },
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function show(
  pathname = "/files",
  wide = true,
  project: string | null = "Example project",
  info = serverInfoSchema.parse(serverInfoFixture),
) {
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    matches: query === "(min-width: 1024px)" && wide,
    media: query,
    onchange: null,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
    dispatchEvent: () => false,
  }));
  const store = createStore();
  store.set(checklistAtom, checklistViewSchema.parse(checklistFixture.checklists[0]));
  store.set(
    serverInfoAtom,
    project === null
      ? null
      : {
          ...info,
          project,
        },
  );
  const onOpenSettings = vi.fn();
  const onOpenHelp = vi.fn();
  const result = render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[pathname]}>
        <div data-loom-plan>
          <PlanHeader onOpenSettings={onOpenSettings} onOpenHelp={onOpenHelp} />
        </div>
      </MemoryRouter>
    </Provider>,
  );
  return { ...result, store, onOpenSettings, onOpenHelp };
}

it.each([true, false])("test_header_account_menu_when_hosted_at_wide_%s", async (wide) => {
  const info = serverInfoSchema.parse(hostedInfoFixture);
  show("/f/demo", wide, info.project, info);
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));

  const trigger = screen.getByRole("button", { name: "Account menu" });
  expect(within(trigger).getByText("Ada")).toBeTruthy();
  const avatar = trigger.querySelector("img");
  expect(avatar?.getAttribute("src")).toBe(hostedInfoFixture.you.person.avatar);
  expect(avatar?.getAttribute("referrerpolicy")).toBe("no-referrer");
  expect(avatar?.getAttribute("alt")).toBe("");
  expect(screen.queryByRole("button", { name: "Share" })).toBeNull();

  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  expect(within(account).getByText("ada@example.test")).toBeTruthy();
  expect(within(account).getByRole("link", { name: "Sign out" }).getAttribute("href")).toBe(
    hostedInfoFixture.hosted.sign_out_url,
  );
});

it.each([true, false])("test_header_omits_account_and_share_when_solo_at_wide_%s", (wide) => {
  show("/f/demo", wide);
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));

  expect(screen.queryByRole("button", { name: "Account menu" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Share" })).toBeNull();
});

it("test_change_nickname_closes_more_in_narrow_header", async () => {
  const info = serverInfoSchema.parse({
    ...hostedInfoFixture,
    hosted: { ...hostedInfoFixture.hosted, open: true },
  });
  const { store } = show("/f/demo", false, info.project, info);
  fireEvent.click(screen.getByRole("button", { name: "More" }));
  fireEvent.click(screen.getByRole("button", { name: "Account menu" }));
  const account = await screen.findByRole("dialog", { name: "Account" });

  fireEvent.click(within(account).getByRole("button", { name: "Change nickname" }));

  expect(store.get(nicknameDialogOpenAtom)).toBe(true);
  expect(screen.queryByRole("dialog", { name: "Account" })).toBeNull();
  expect(screen.queryByRole("dialog", { name: "More" })).toBeNull();
});

it("test_roles_opens_from_more_and_returns_focus_on_close", async () => {
  const info = serverInfoSchema.parse(hostedInfoFixture);
  vi.stubGlobal(
    "fetch",
    vi.fn(async () =>
      Response.json({
        owners: [],
        grants: [],
        groups: [],
        pending: [],
        log: [],
        may_manage: false,
        groups_known: false,
      }),
    ),
  );
  show("/f/demo", false, info.project, info);
  const more = screen.getByRole("button", { name: "More" });
  fireEvent.click(more);
  fireEvent.click(
    within(screen.getByRole("dialog", { name: "More" })).getByRole("button", {
      name: "Roles",
    }),
  );
  const dialog = await screen.findByRole("dialog", { name: "Roles" });
  expect(screen.queryByRole("dialog", { name: "More" })).toBeNull();
  await within(dialog).findByText("Everyone else who signs in can view this feature.");
  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(document.activeElement).toBe(more));
});

it.each([
  ["/", false],
  ["/f/demo", true],
] as const)("test_roles_hidden_on_%s_with_open_mode_%s", (path, open) => {
  const info = serverInfoSchema.parse({
    ...hostedInfoFixture,
    hosted: { ...hostedInfoFixture.hosted, open },
  });
  show(path, true, info.project, info);
  expect(screen.queryByRole("button", { name: "Roles" })).toBeNull();
});

it.each([true, false])("hides Roles for a missing feature at wide=%s", (wide) => {
  const info = serverInfoSchema.parse(hostedInfoFixture);
  show("/f/missing", wide, info.project, info);
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));

  expect(screen.queryByRole("button", { name: "Roles" })).toBeNull();
});

it("links the Loom logo to the planner home", () => {
  show();

  const link = screen.getByRole("link", { name: "Loom planner home" });
  expect(link.getAttribute("href")).toBe("/");
  expect(link.querySelector("svg")).not.toBeNull();
});

it("shows the route feature's slug in the switcher", () => {
  show("/f/demo");

  const switcher = screen.getByRole("button", { name: "Switch feature, current: demo" });
  expect(switcher.querySelector(".plan-switcher-title")?.textContent).toBe("demo");
});

it.each(["/", "/new", "/files", "/plans/standalone"])(
  "shows only Home in the selector on %s",
  (pathname) => {
    show(pathname);
    const switcher = screen.getByRole("button", { name: "Home, switch feature" });
    expect(switcher.textContent).toBe("Home");
    expect(screen.queryByRole("link", { name: "Home" })).toBeNull();
  },
);

it("keeps the route feature name before the server info arrives", () => {
  show("/f/demo", true, null);

  expect(screen.getByRole("button", { name: "Switch feature, current: demo" })).toBeTruthy();
});

it("includes the shared theme toggle", () => {
  show();

  expect(screen.getByRole("button", { name: /^Switch to/ })).toBeTruthy();
});

it("labels Settings and Help beside their icons", () => {
  show();

  expect(screen.getByRole("button", { name: "Settings" }).textContent).toBe("Settings");
  expect(screen.getByRole("button", { name: "Help" }).textContent).toBe("Help");
});

it("opens settings with its callback", () => {
  const { onOpenSettings, onOpenHelp } = show();

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));

  expect(onOpenSettings).toHaveBeenCalledOnce();
  expect(onOpenHelp).not.toHaveBeenCalled();
});

it("opens help with its callback", () => {
  const { onOpenSettings, onOpenHelp } = show();

  fireEvent.click(screen.getByRole("button", { name: "Help" }));

  expect(onOpenHelp).toHaveBeenCalledOnce();
  expect(onOpenSettings).not.toHaveBeenCalled();
});

const NO_PROGRESS = '.plan-next-step, .plan-header-rail, [class*="plan-step"]';
const STEP_ROUTE = /^\/f\/[^/]+\/(vision|product|metaplan|engineering|pressure|run)(\/|$)/;

/**
 * The class selector above misses a rail under any other class name. A rail is a list of steps or
 * links to the step routes whatever it is called, so the header must hold neither.
 */
function expectNoStepNavigation(): void {
  const header = screen.getByRole("banner");
  const toSteps = within(header)
    .queryAllByRole("link")
    .filter((link) => STEP_ROUTE.test(link.getAttribute("href") ?? ""));
  expect(toSteps).toEqual([]);
  expect(within(header).queryAllByRole("list")).toEqual([]);
}

it.each(["/f/demo", "/f/demo/product", "/f/demo/engineering/planning"])(
  "draws no step rail or next-step card on feature route %s",
  (pathname) => {
    const { container } = show(pathname);

    expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();
    expect(screen.queryByTitle(NEXT_STEP)).toBeNull();
    expect(container.querySelector(NO_PROGRESS)).toBeNull();
    expectNoStepNavigation();
  },
);

it.each(["/", "/new", "/files", "/plans/standalone"])(
  "omits feature progress on %s after a feature was selected",
  (pathname) => {
    const { store } = show(pathname);

    expect(store.get(activeFeatureAtom)).toBe("demo");
    expect(screen.getByRole("button", { name: /, switch feature$/ })).toBeTruthy();
    expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();
    expect(screen.queryByTitle(NEXT_STEP)).toBeNull();
  },
);

it.each(["/f/other", "/f/other/product", "/f/other/engineering/planning"])(
  "names the route feature on %s while the active feature is stale",
  (pathname) => {
    const { store } = show(pathname);

    expect(store.get(activeFeatureAtom)).toBe("demo");
    expect(screen.getByRole("button", { name: "Switch feature, current: other" })).toBeTruthy();
    expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();
  },
);

it("keeps no feature progress when navigating from a feature to Files", () => {
  const { store } = show("/f/demo");

  fireEvent.click(screen.getByRole("link", { name: "Files" }));

  expect(store.get(activeFeatureAtom)).toBe("demo");
  expect(screen.queryByRole("list", { name: "Steps" })).toBeNull();
  expect(screen.queryByTitle(NEXT_STEP)).toBeNull();
});

it("uses the overflow control below 1024px and draws no rail or card", () => {
  const { container } = show("/f/demo", false);

  expect(screen.getByRole("button", { name: "More" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Step \d of 6/ })).toBeNull();
  expect(screen.queryByText(OFFER_LABEL)).toBeNull();
  expect(container.querySelector(NO_PROGRESS)).toBeNull();
  expectNoStepNavigation();
});

it("keeps one row of logo, identity, activity and overflow on phones", () => {
  const { container } = show("/f/demo", false);
  const controls = container.querySelector<HTMLDivElement>(".plan-header-controls")!;

  expect(controls.classList.contains("header-controls")).toBe(true);
  expect(controls.parentElement!.classList.contains("plan-appbar")).toBe(true);
  expect(within(controls).getByRole("button", { name: "More" })).toBeTruthy();
  expect(within(controls).getByRole("button", { name: "Chat" })).toBeTruthy();
  // Everything else sits behind the overflow menu.
  for (const name of ["Settings", "Help", /^Switch to/]) {
    expect(within(controls).queryByRole("button", { name })).toBeNull();
  }
  expect(within(controls).queryByRole("link", { name: "Files" })).toBeNull();
});

it("shows no chat button where the dock mounts no panel", () => {
  show("/", false);

  expect(screen.queryByRole("button", { name: "Chat" })).toBeNull();
});

it.each([true, false])("keeps the app bar to one row at wide=%s", (wide) => {
  const { container } = show("/f/demo", wide);

  const bar = container.querySelector(".plan-appbar")!;
  expect(container.querySelectorAll(".plan-appbar")).toHaveLength(1);
  expect(bar.querySelector(NO_PROGRESS)).toBeNull();
  // Logo, identity and the controls cluster are the row's only three cells.
  expect([...bar.children].map((cell) => cell.className)).toEqual([
    "plan-logo-link",
    "plan-identity",
    "plan-header-controls header-controls",
  ]);
});

it("lists no operation as in progress when idle", () => {
  show();

  expect(screen.queryByRole("button", { name: /in progress/i })).toBeNull();
  expect(screen.queryByText(/in progress/i)).toBeNull();
});

it.each([true, false])("test_header_chooses_hosted_presence_at_wide_%s", async (wide) => {
  const info = serverInfoSchema.parse(hostedInfoFixture);
  show("/f/demo", wide, info.project, info);
  // The pointer switches live in the account menu; no separate pointer icon is drawn.
  expect(screen.queryByRole("button", { name: "Pointer settings" })).toBeNull();
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));
  expect(screen.queryByRole("button", { name: /^People here:/ })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Account menu" }));
  const account = await screen.findByRole("dialog", { name: "Account" });
  for (const name of ["Share my pointer", "Show others' pointers"]) {
    expect(within(account).getByRole("switch", { name })).toBeTruthy();
  }
});
