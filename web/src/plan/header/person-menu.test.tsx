import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { nicknameDialogOpenAtom, PersonMenu } from "@/plan/header/person-menu";
import { hueColour } from "@/plan/live/hue";
import {
  handlePresenceList,
  presenceRouteFeatureAtom,
  shareMyPointerAtom,
  showOthersPointersAtom,
} from "@/plan/live/presence-atoms";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
});

function show({
  open = false,
  avatar = hostedInfoFixture.you.person.avatar,
}: { open?: boolean; avatar?: string | null } = {}) {
  const store = createStore();
  const info = serverInfoSchema.parse({
    ...hostedInfoFixture,
    hosted: { ...hostedInfoFixture.hosted, open },
    you: {
      ...hostedInfoFixture.you,
      person: { ...hostedInfoFixture.you.person, display_name: "Ada Lovelace", avatar },
    },
  });
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  render(
    <Provider store={store}>
      <PersonMenu />
    </Provider>,
  );
  return { info, store, trigger: screen.getByRole("button", { name: /Account menu/ }) };
}

it("test_trigger_name_keeps_the_visible_name_first", () => {
  const { trigger } = show();
  // WCAG 2.5.3: the accessible name starts with the label a sighted person reads.
  expect(trigger.getAttribute("aria-label")).toBe("Ada Lovelace, Account menu");
  expect(trigger.textContent).toContain("Ada Lovelace");
});

it("test_avatar_shows_initials_when_absent", () => {
  const { trigger } = show({ avatar: null });
  expect(trigger.querySelector("img")).toBeNull();
  expect(within(trigger).getByText("AL")).toBeTruthy();
});

it("test_avatar_falls_back_on_error_and_retries_when_url_changes", () => {
  const { info, store, trigger } = show();
  fireEvent.error(trigger.querySelector("img")!);
  expect(trigger.querySelector("img")).toBeNull();
  expect(within(trigger).getByText("AL")).toBeTruthy();

  const avatar = "https://images.example.test/new-ada.png";
  act(() => {
    store.set(youAtom, {
      ...info.you,
      person: { ...info.you.person!, avatar },
    });
  });
  expect(trigger.querySelector("img")?.getAttribute("src")).toBe(avatar);
});

it("test_account_menu_opens_nickname_dialog_when_open_planner", async () => {
  const { store, trigger } = show({ open: true });
  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  expect(within(account).queryByRole("link", { name: "Sign out" })).toBeNull();
  expect(within(account).queryByRole("button", { name: "People" })).toBeNull();
  expect(store.get(nicknameDialogOpenAtom)).toBe(false);

  const change = within(account).getByRole("button", { name: "Change nickname" });
  expect(change.getAttribute("aria-haspopup")).toBe("dialog");
  fireEvent.click(change);

  expect(store.get(nicknameDialogOpenAtom)).toBe(true);
  expect(screen.queryByRole("dialog", { name: "Account" })).toBeNull();
});

it("test_provider_account_opens_people_and_restores_focus_on_close", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () =>
      Response.json({
        people: [],
        log: [],
        may_manage: false,
      }),
    ),
  );
  const { trigger } = show();
  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  fireEvent.click(within(account).getByRole("button", { name: "People" }));

  const people = await screen.findByRole("dialog", { name: "People" });
  await waitFor(() => expect(account.isConnected).toBe(false));
  fireEvent.click(within(people).getByRole("button", { name: "Close" }));

  await waitFor(() => expect(document.activeElement).toBe(trigger));
});

it("test_account_trigger_updates_after_nickname_changes", () => {
  const { info, store, trigger } = show({ open: true });
  act(() => {
    store.set(youAtom, {
      ...info.you,
      person: { ...info.you.person!, display_name: "Augusta" },
    });
  });
  expect(within(trigger).getByText("Augusta")).toBeTruthy();
});

it("shows People without an actions list if the provider has no sign-out URL", async () => {
  const { info, store, trigger } = show();
  act(() => {
    store.set(
      serverInfoAtom,
      serverInfoSchema.parse({
        ...info,
        hosted: { ...info.hosted, sign_out_url: null },
      }),
    );
  });
  fireEvent.click(trigger);
  const account = within(await screen.findByRole("dialog", { name: "Account" }));
  expect(account.getByRole("button", { name: "People" })).toBeTruthy();
  expect(account.queryByRole("list")).toBeNull();
});

it("test_open_mode_menu_says_who_sees_the_nickname", async () => {
  const { trigger } = show({ open: true });
  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  expect(
    within(account).getByText("Everyone with the link sees you by this nickname."),
  ).toBeTruthy();
  expect(within(account).getByText("Ada Lovelace")).toBeTruthy();
});

it("test_pointer_switches_show_their_state_and_change_the_preferences", async () => {
  const { store, trigger } = show({ open: true });
  fireEvent.click(trigger);
  const account = within(await screen.findByRole("dialog", { name: "Account" }));
  expect(screen.queryByRole("button", { name: "Pointer settings" })).toBeNull();

  const share = account.getByRole<HTMLInputElement>("switch", { name: "Share my pointer" });
  const others = account.getByRole<HTMLInputElement>("switch", { name: "Show others' pointers" });
  expect([share.checked, others.checked]).toEqual([true, true]);

  fireEvent.click(share);
  expect(store.get(shareMyPointerAtom)).toBe(false);
  expect(share.checked).toBe(false);
  fireEvent.click(others);
  expect(store.get(showOthersPointersAtom)).toBe(false);
  expect(others.checked).toBe(false);
});

it("test_showing_others_pointers_is_a_local_choice_and_sends_no_server_command", async () => {
  const { store, trigger } = show({ open: true });
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  fireEvent.click(trigger);
  const account = within(await screen.findByRole("dialog", { name: "Account" }));

  fireEvent.click(account.getByRole("switch", { name: "Show others' pointers" }));

  expect(store.get(showOthersPointersAtom)).toBe(false);
  expect(fake.sent).toEqual([]);
});

it("test_avatar_wears_your_colour_only_where_you_are_present", () => {
  const { info, store, trigger } = show({ open: true });
  const ring = () =>
    trigger
      .querySelector<HTMLElement>(".live-presence-avatar")!
      .style.getPropertyValue("--presence-avatar-colour");
  expect(ring()).toBe("var(--muted-foreground)");

  act(() => {
    store.set(presenceRouteFeatureAtom, "alpha");
    handlePresenceList(store, {
      type: "live_presence",
      event: "presence_list",
      feature: "alpha",
      entries: [
        {
          person: info.you.person!.id,
          name: "Ada Lovelace",
          role: "owner",
          slot: 1,
          sharing: true,
          claude: false,
          colour: { hue: 300 },
          location: { kind: "page", label: "Vision" },
          away: false,
        },
      ],
    });
  });
  expect(ring()).toBe(hueColour({ hue: 300 }));
});
