import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { rolesViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { renderAt } from "@/plan/header/shell-contracts-kit";
import { RolesDialog } from "@/plan/members/roles-dialog";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

const ada = hostedInfo.you.person;
const bo = { id: "bo", display_name: "Bo Lee", email: "bo@example.test" };
const cy = { id: "cy", display_name: "Cy Lee", email: "cy@example.test" };
const initial = rolesViewSchema.parse({
  owners: [{ person: cy }],
  grants: [
    { person: ada, role: "editor" },
    { person: bo, role: "commenter" },
  ],
  groups: [],
  pending: [],
  log: [],
  may_manage: false,
  groups_known: false,
});

type View = typeof initial;

function show({
  view = () => initial,
  post = () => Response.json({}),
  emailIdentifies = true,
}: {
  view?: () => View;
  post?: () => Response;
  emailIdentifies?: boolean;
} = {}) {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  store.set(
    serverInfoAtom,
    serverInfoSchema.parse({
      ...hostedInfo,
      hosted: { ...hostedInfo.hosted, email_identifies: emailIdentifies },
    }),
  );
  const fetch = vi.fn(async (path: string, init?: RequestInit) => {
    if (path === "/api/roles/set") return post();
    if (path === "/api/roles?feature=alpha") return Response.json(view());
    if (path === "/api/people?q=Bo") return Response.json({ people: [bo] });
    throw new Error(`Unexpected request ${init?.method} ${path}`);
  });
  vi.stubGlobal("fetch", fetch);
  const component = renderAt(
    "/f/alpha",
    <RolesDialog feature="alpha" onClose={() => {}} restoreFocus={() => {}} />,
    store,
  );
  return { ...fake, ...component, fetch };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function openRoleMenu(name: RegExp) {
  const trigger = await screen.findByRole("button", { name });
  fireEvent.keyDown(trigger, { key: "Enter" });
  const menu = await screen.findByRole("menu");
  return { trigger, menu };
}

function options(menu: HTMLElement) {
  return within(menu)
    .getAllByRole("menuitem")
    .map((item) => item.textContent);
}

it("test_read_only_list_only_offers_lower_roles_on_the_viewers_row", async () => {
  show();
  const trigger = await screen.findByRole("button", { name: /Change role for Ada/ });
  expect(screen.getAllByRole("button", { name: /Change role for/ })).toEqual([trigger]);
  expect(screen.queryByRole("button", { name: "Grant" })).toBeNull();
  const { menu } = await openRoleMenu(/Change role for Ada/);
  expect(options(menu)).toEqual(["Viewer", "Commenter"]);
});

it("test_owner_can_step_down_on_their_own_row", async () => {
  show({
    view: () => ({
      ...initial,
      owners: [{ person: ada }, { person: cy }],
      grants: [],
      may_manage: true,
    }),
  });
  await screen.findByRole("button", { name: /Change role for Ada/ });
  expect(screen.queryByRole("button", { name: /Change role for Cy Lee/ })).toBeNull();
  const { menu } = await openRoleMenu(/Change role for Ada/);
  expect(options(menu)).toEqual(["Viewer", "Commenter", "Editor"]);
});

it("test_managed_list_keeps_other_owners_read_only_and_shows_row_refusals", async () => {
  const result = show({
    view: () => ({ ...initial, may_manage: true }),
    post: () =>
      Response.json(
        { error: "owner_protected", message: "Only an owner can lower their own role." },
        { status: 403 },
      ),
  });
  await screen.findByRole("button", { name: /Change role for Bo Lee/ });
  expect(screen.queryByRole("button", { name: /Change role for Cy Lee/ })).toBeNull();
  expect(screen.getByRole("button", { name: "Grant" })).toBeTruthy();

  const { trigger, menu } = await openRoleMenu(/Change role for Bo Lee/);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Editor" }));
  const row = trigger.closest("li")!;
  expect((await within(row).findByRole("alert")).textContent).toBe(
    "Only an owner can lower their own role.",
  );
  expect(result.fetch).toHaveBeenLastCalledWith(
    "/api/roles/set",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({ feature: "alpha", who: bo.id, role: "editor" }),
    }),
  );
});

it("test_open_list_refreshes_only_for_its_features_members_changes", async () => {
  let view = initial;
  const result = show({ view: () => view });
  await screen.findByText(bo.display_name);
  view = { ...view, grants: [] };
  result.receive({ type: "members_changed", feature: "beta" });
  expect(result.fetch).toHaveBeenCalledTimes(1);

  result.receive({ type: "members_changed", feature: "alpha" });
  await waitFor(() => expect(screen.queryByText(bo.display_name)).toBeNull());
  expect(result.fetch).toHaveBeenCalledTimes(2);
  result.unmount();
  expect(result.count("members_changed")).toBe(0);
});

it("test_log_lists_newest_changes_first_and_names_known_people", async () => {
  show({
    view: () => ({
      ...initial,
      log: [
        {
          actor: ada,
          subject_kind: "person",
          subject: bo.email,
          subject_person: null,
          kind: "granted",
          role: "editor",
          at: "2026-12-01T10:00:00Z",
        },
        {
          actor: bo,
          subject_kind: "person",
          subject: bo.id,
          subject_person: bo,
          kind: "role_changed",
          role: "viewer",
          at: "2026-12-01T11:00:00Z",
        },
      ],
    }),
  });
  const first = await screen.findByText("Bo Lee lowered their role to viewer");
  const second = screen.getByText("Ada made bo@example.test an editor");
  expect(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

it("test_entra_suggests_known_ids_and_keeps_a_typed_email_as_typed", async () => {
  const result = show({
    view: () => ({ ...initial, may_manage: true }),
    emailIdentifies: false,
  });
  const field = await screen.findByRole("combobox", { name: "Entra object ID" });
  expect(field.getAttribute("placeholder")).toBe("Entra object ID");
  fireEvent.change(field, { target: { value: "Bo" } });
  await waitFor(() => {
    const option = document.querySelector(`datalist option[value="${bo.id}"]`);
    expect(option?.getAttribute("label")).toBe("Bo Lee (bo@example.test)");
  });

  fireEvent.change(field, { target: { value: bo.email } });
  fireEvent.click(screen.getByRole("button", { name: "Grant" }));
  expect(result.fetch).toHaveBeenCalledWith(
    "/api/roles/set",
    expect.objectContaining({
      body: JSON.stringify({ feature: "alpha", who: bo.email, role: "commenter" }),
    }),
  );
  await waitFor(() => expect((field as HTMLInputElement).value).toBe(""));
});
