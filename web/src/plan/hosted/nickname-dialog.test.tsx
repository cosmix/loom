import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { nicknameDialogOpenAtom } from "@/plan/header/person-menu";
import { NicknameDialog } from "@/plan/hosted/nickname-dialog";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

function mount(needsNickname: boolean, open = true) {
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
  expect(input.maxLength).toBe(32);
  expect(save.disabled).toBe(true);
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
