import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { nicknameDialogOpenAtom, PersonMenu } from "@/plan/header/person-menu";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

afterEach(() => {
  cleanup();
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
  return { info, store, trigger: screen.getByRole("button", { name: "Account menu" }) };
}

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

  fireEvent.click(within(account).getByRole("button", { name: "Change nickname" }));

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
