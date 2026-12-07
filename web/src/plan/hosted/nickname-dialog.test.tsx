import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { nicknameDialogOpenAtom, PersonMenu } from "@/plan/header/person-menu";
import { NicknameDialog } from "@/plan/hosted/nickname-dialog";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

function mount(needsNickname: boolean, open = true, withMenu = false) {
  const store = createStore();
  initClient(store);
  store.set(
    serverInfoAtom,
    serverInfoSchema.parse({
      ...hostedInfo,
      hosted: { ...hostedInfo.hosted, open, needs_nickname: needsNickname },
    }),
  );
  render(
    <Provider store={store}>
      {withMenu && <PersonMenu />}
      <NicknameDialog />
    </Provider>,
  );
  return store;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_requires_a_nickname_and_saves_trimmed_input", async () => {
  const you = {
    ...hostedInfo.you,
    name: "River",
    person: { id: "nick:river", display_name: "River" },
  };
  const fetchMock = vi.fn().mockResolvedValue(Response.json(you));
  vi.stubGlobal("fetch", fetchMock);
  const store = mount(true);

  const dialog = screen.getByRole("dialog", { name: "Choose a nickname" });
  const input = within(dialog).getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(input.maxLength).toBe(-1);
  expect(save.getAttribute("aria-disabled")).toBe("true");
  expect(within(dialog).queryByRole("button", { name: "Close" })).toBeNull();
  fireEvent.keyDown(input, { key: "Escape" });
  expect(dialog.isConnected).toBe(true);

  fireEvent.change(input, { target: { value: "  River  " } });
  fireEvent.click(save);

  expect(fetchMock).toHaveBeenCalledWith(
    "/api/nickname",
    expect.objectContaining({ method: "POST", body: '{"nickname":"River"}' }),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(store.get(youAtom)).toEqual(you);
  expect(store.get(serverInfoAtom)?.hosted?.needs_nickname).toBe(false);
});

it("test_shows_a_bad_nickname_message_and_clears_the_request_after_retry", async () => {
  const message = "Choose another nickname.";
  const you = {
    ...hostedInfo.you,
    name: "River",
    person: { ...hostedInfo.you.person, display_name: "River" },
  };
  const fetchMock = vi
    .fn()
    .mockResolvedValueOnce(Response.json({ error: "bad_nickname", message }, { status: 400 }))
    .mockResolvedValueOnce(Response.json(you));
  vi.stubGlobal("fetch", fetchMock);
  const store = mount(false);
  act(() => store.set(nicknameDialogOpenAtom, true));

  const input = screen.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  expect(input.value).toBe(hostedInfo.you.person.display_name);
  fireEvent.change(input, { target: { value: "River" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  expect((await screen.findByRole("alert")).textContent).toBe(message);
  expect(input.value).toBe("River");
  expect(store.get(nicknameDialogOpenAtom)).toBe(true);
  expect(store.get(youAtom)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(store.get(nicknameDialogOpenAtom)).toBe(false);
  expect(store.get(youAtom)).toEqual(you);
});

it("test_resets_the_menu_request_on_dismissal", () => {
  const store = mount(false);
  act(() => store.set(nicknameDialogOpenAtom, true));
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(store.get(nicknameDialogOpenAtom)).toBe(false);
});

it("test_ignores_nickname_requests_when_a_provider_is_configured", () => {
  const store = mount(false, false);
  act(() => store.set(nicknameDialogOpenAtom, true));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("test_preview_follows_the_field_and_save_waits_for_a_valid_nickname", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const input = dialog.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(input.getAttribute("aria-describedby")).toBeTruthy();
  expect(document.getElementById(input.getAttribute("aria-describedby")!)?.textContent).toContain(
    "1 to 32 characters.",
  );
  expect(dialog.getByText("Your nickname")).toBeTruthy();

  fireEvent.change(input, { target: { value: "   " } });
  expect(save.getAttribute("aria-disabled")).toBe("true");

  fireEvent.change(input, { target: { value: "  River Reader " } });
  expect(save.getAttribute("aria-disabled")).toBeNull();
  expect(dialog.getByText("River Reader")).toBeTruthy();
  expect(dialog.getByText("12/32")).toBeTruthy();

  fireEvent.change(input, { target: { value: "x".repeat(33) } });
  expect(save.getAttribute("aria-disabled")).toBe("true");
});

it("test_a_blocked_save_stays_focusable_is_described_by_the_rule_and_posts_nothing", () => {
  const fetchMock = vi.fn();
  vi.stubGlobal("fetch", fetchMock);
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });

  expect(save.hasAttribute("disabled")).toBe(false);
  expect(document.getElementById(save.getAttribute("aria-describedby")!)?.textContent).toContain(
    "1 to 32 characters.",
  );
  fireEvent.click(save);
  fireEvent.submit(save.closest("form")!);
  expect(fetchMock).not.toHaveBeenCalled();
});

it("test_required_prompt_offers_one_field_and_one_button", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: /nickname/i }));
  // The open-planner journey fills the only textbox and presses the only button.
  expect(dialog.getAllByRole("textbox")).toHaveLength(1);
  expect(dialog.getAllByRole("button")).toHaveLength(1);
});

it("test_counts_characters_of_the_trimmed_name_not_utf16_units", () => {
  mount(true);
  const dialog = within(screen.getByRole("dialog", { name: "Choose a nickname" }));
  const input = dialog.getByRole<HTMLInputElement>("textbox", { name: "Nickname" });
  const save = dialog.getByRole<HTMLButtonElement>("button", { name: "Save" });

  // 32 emoji are 64 UTF-16 units and the surrounding spaces do not count: still a valid name.
  fireEvent.change(input, { target: { value: ` ${"\u{1F600}".repeat(32)} ` } });
  expect(input.value.length).toBe(66);
  expect(save.getAttribute("aria-disabled")).toBeNull();
  expect(dialog.getByText("32/32")).toBeTruthy();

  fireEvent.change(input, { target: { value: "\u{1F600}".repeat(33) } });
  expect(save.getAttribute("aria-disabled")).toBe("true");
  expect(dialog.getByText("33/32").getAttribute("data-over")).toBe("true");
  const rule = document.getElementById(save.getAttribute("aria-describedby")!);
  expect(rule?.textContent).toContain("1 to 32 characters.");
});

async function openFromAccountMenu() {
  const store = mount(false, true, true);
  const trigger = screen.getByRole("button", { name: /, Account menu$/ });
  act(() => trigger.focus());
  fireEvent.click(trigger);
  const account = await screen.findByRole("dialog", { name: "Account" });
  fireEvent.click(within(account).getByRole("button", { name: "Change nickname" }));
  const dialog = await screen.findByRole("dialog", { name: "Change nickname" });
  return { store, trigger, dialog };
}

it("test_escape_returns_focus_to_the_account_menu_trigger", async () => {
  const { trigger, dialog } = await openFromAccountMenu();
  fireEvent.keyDown(within(dialog).getByRole("textbox"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(trigger));
});

it("test_save_returns_focus_to_the_account_menu_trigger", async () => {
  const you = {
    ...hostedInfo.you,
    person: { ...hostedInfo.you.person, display_name: "River" },
  };
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json(you)));
  const { trigger, dialog } = await openFromAccountMenu();
  fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: "River" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(trigger));
});
