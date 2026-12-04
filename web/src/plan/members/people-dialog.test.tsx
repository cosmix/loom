import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { levelsViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { renderAt } from "@/plan/header/shell-contracts-kit";
import { PeopleDialog } from "@/plan/members/people-dialog";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

const ada = hostedInfo.you.person;
const bo = { id: "bo", display_name: "Bo Lee", email: "bo@example.test" };
const cy = { id: "cy", display_name: "Cy Lee" };
const initial = levelsViewSchema.parse({
  people: [
    { person: ada, level: "superowner", configured: false },
    { person: bo, level: null, configured: false },
    { person: cy, level: "superowner", configured: true },
  ],
  log: [],
  may_manage: true,
});

function show({
  view = () => initial,
  post = () => Response.json({ ok: true }),
}: {
  view?: () => typeof initial;
  post?: () => Response;
} = {}) {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
  const fetch = vi.fn(async (path: string, init?: RequestInit) => {
    if (path === "/api/levels" && init?.method === "GET") return Response.json(view());
    if (path === "/api/levels/set" && init?.method === "POST") return post();
    throw new Error(`Unexpected request ${init?.method} ${path}`);
  });
  vi.stubGlobal("fetch", fetch);
  const component = renderAt(
    "/",
    <PeopleDialog onClose={() => {}} restoreFocus={() => {}} />,
    store,
  );
  return { ...fake, ...component, fetch };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function openLevelMenu(name: RegExp) {
  const trigger = await screen.findByRole("button", { name });
  fireEvent.keyDown(trigger, { key: "Enter" });
  const menu = await screen.findByRole("menu");
  return { menu, row: trigger.closest("li")! };
}

it("test_step_down_shows_only_lower_levels_and_reports_a_refusal_on_the_row", async () => {
  const message = "Make someone else a superowner first.";
  const { fetch } = show({
    post: () => Response.json({ error: "last_superowner", message }, { status: 409 }),
  });
  const { menu, row } = await openLevelMenu(/Change level for Ada/);
  expect(
    within(menu)
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual(["Owner", "None"]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "None" }));
  expect((await within(row).findByRole("alert")).textContent).toBe(message);
  expect(fetch).toHaveBeenLastCalledWith(
    "/api/levels/set",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({ person: ada.id, level: "none" }),
    }),
  );
  expect(within(row).getByText("Superowner")).toBeTruthy();
});

it("test_configured_superowner_has_no_step_down_menu", async () => {
  show({
    view: () => ({
      ...initial,
      people: initial.people.map((row) =>
        row.person.id === ada.id ? { ...row, configured: true } : row,
      ),
    }),
  });
  const name = await screen.findByText(ada.display_name);
  const row = within(name.closest("li")!);
  expect(row.getByText("Set by your operator")).toBeTruthy();
  expect(row.queryByRole("button")).toBeNull();
  expect(screen.getByRole("button", { name: /Change level for Bo Lee/ })).toBeTruthy();
});

it("test_post_refetches_and_renders_the_level_and_newest_log_entry", async () => {
  let view: typeof initial = {
    ...initial,
    log: [
      { subject: ada.id, subject_person: ada, level: "superowner", at: "2026-12-01T10:00:00Z" },
    ],
  };
  const result = show({
    view: () => view,
    post: () => {
      view = {
        ...view,
        people: view.people.map((row) =>
          row.person.id === bo.id ? { ...row, level: "owner" } : row,
        ),
        log: [
          ...view.log,
          {
            actor: ada,
            subject: bo.id,
            subject_person: bo,
            level: "owner",
            at: "2026-12-01T11:00:00Z",
          },
        ],
      };
      return Response.json({ ok: true });
    },
  });
  const { menu, row } = await openLevelMenu(/Change level for Bo Lee/);
  expect(
    within(menu)
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual(["Superowner", "Owner", "None"]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Owner" }));

  expect(await within(row).findByText("Owner")).toBeTruthy();
  expect(within(row).getByText(bo.email)).toBeTruthy();
  const rows = screen.getByRole("heading", { name: "Level changes" }).nextElementSibling!.children;
  expect(rows[0]?.textContent).toContain("Ada made Bo Lee an owner");
  expect(rows[1]?.textContent).toContain("Ada became a superowner");
  expect(result.fetch).toHaveBeenCalledTimes(3);
});

it("test_level_changed_refreshes_open_dialog_and_unsubscribes_on_close", async () => {
  let view = initial;
  const result = show({ view: () => view });
  const name = await screen.findByText(ada.display_name);
  const row = within(name.closest("li")!);
  expect(row.getByRole("button", { name: /Change level for Ada/ })).toBeTruthy();
  view = {
    ...initial,
    may_manage: false,
    people: initial.people.map((entry) =>
      entry.person.id === ada.id ? { ...entry, level: "owner" } : entry,
    ),
  };
  result.receive({ type: "level_changed", level: "owner" });
  await waitFor(() => expect(row.queryByRole("button")).toBeNull());
  expect(row.getByText("Owner")).toBeTruthy();
  result.unmount();
  expect(result.count("level_changed")).toBe(0);
});
