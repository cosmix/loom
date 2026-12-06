import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { Overflow } from "@/plan/header/overflow";
import { NicknameDialog } from "@/plan/hosted/nickname-dialog";
import { serverInfoAtom } from "@/plan/state/atoms";

afterEach(cleanup);

function show() {
  const onOpenSettings = vi.fn();
  const onOpenHelp = vi.fn();
  render(
    <Provider store={createStore()}>
      <MemoryRouter initialEntries={["/"]}>
        <Overflow onOpenSettings={onOpenSettings} onOpenHelp={onOpenHelp} />
      </MemoryRouter>
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "More" }));
  return { onOpenSettings, onOpenHelp };
}

describe("Overflow", () => {
  it("holds the view switch, presence, theme, Settings and Help in solo mode", async () => {
    show();

    const menu = await screen.findByRole("dialog", { name: "More" });
    expect(within(menu).getByRole("navigation", { name: "Views" })).toBeTruthy();
    expect(within(menu).getByRole("button", { name: /^People here/ })).toBeTruthy();
    expect(within(menu).queryByRole("button", { name: "Share" })).toBeNull();
    expect(within(menu).getByRole("button", { name: /^Switch to/ })).toBeTruthy();
    expect(within(menu).getByRole("button", { name: "Settings" }).textContent).toBe("Settings");
    expect(within(menu).getByRole("button", { name: "Help" }).textContent).toBe("Help");
  });

  it.each([
    ["Settings", "onOpenSettings"],
    ["Help", "onOpenHelp"],
  ] as const)("closes before %s opens its dialog", async (name, callback) => {
    const actions = show();
    const menu = await screen.findByRole("dialog", { name: "More" });

    fireEvent.click(within(menu).getByRole("button", { name }));

    expect(actions[callback]).toHaveBeenCalledOnce();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "More" })).toBeNull());
  });

  it("returns focus to More after the nickname dialog closes, since the account menu is gone", async () => {
    const store = createStore();
    store.set(
      serverInfoAtom,
      serverInfoSchema.parse({ ...hostedInfo, hosted: { ...hostedInfo.hosted, open: true } }),
    );
    render(
      <Provider store={store}>
        <MemoryRouter initialEntries={["/"]}>
          <Overflow onOpenSettings={vi.fn()} onOpenHelp={vi.fn()} />
          <NicknameDialog />
        </MemoryRouter>
      </Provider>,
    );
    const more = screen.getByRole("button", { name: "More" });
    fireEvent.click(more);
    const menu = await screen.findByRole("dialog", { name: "More" });
    fireEvent.click(within(menu).getByRole("button", { name: "Account menu" }));
    const account = await screen.findByRole("dialog", { name: "Account" });
    fireEvent.click(within(account).getByRole("button", { name: "Change nickname" }));

    const dialog = await screen.findByRole("dialog", { name: "Change nickname" });
    fireEvent.keyDown(within(dialog).getByRole("textbox"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(more));
  });
});
