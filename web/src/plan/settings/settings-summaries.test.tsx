import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import authoringFixture from "@/plan/api/fixtures/authoring.json";
import hostedServerFixture from "@/plan/api/fixtures/server-info-hosted.json";
import serverFixture from "@/plan/api/fixtures/server-info.json";
import panelFixture from "@/plan/api/fixtures/summary-panel.json";
import { authoringViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { authoringAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { panelLoadAtom, summaryReloadAtom, SummaryFeedHost } from "@/plan/summaries/state";
import { SettingsDialog } from "./settings-dialog";
import { openPane, renderPane, useSettingsTestLifecycle } from "./settings-dialog-kit";

useSettingsTestLifecycle();

const soloServer = serverInfoSchema.parse({
  ...serverFixture,
  read_only: [],
  summaries_auto: false,
});

function soloAuthorStore() {
  const store = createStore();
  store.set(serverInfoAtom, soloServer);
  store.set(youAtom, soloServer.you);
  store.set(authoringAtom, authoringViewSchema.parse(authoringFixture));
  return store;
}

function autoRebuildSwitch() {
  return screen.getByRole<HTMLInputElement>("switch", {
    name: "Rebuild summaries automatically",
  });
}

it.each([false, true])("test_summary_switch_locked_when_hosted (%s)", async (enabled) => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  const server = serverInfoSchema.parse({ ...hostedServerFixture, summaries_auto: enabled });
  store.set(serverInfoAtom, server);
  renderPane("Summaries", store);
  const toggle = autoRebuildSwitch();
  expect(toggle.checked).toBe(enabled);
  expect(toggle.disabled).toBe(true);
  expect(screen.getByText("Set by your operator")).toBeTruthy();

  await act(async () => fireEvent.click(toggle));
  expect(fetch).not.toHaveBeenCalled();
});

it("test_summary_switch_follows_solo_save_and_next_hello", async () => {
  const store = soloAuthorStore();
  localStorage.setItem(`loom-plan:${soloServer.project_key}:auto-rebuild-summaries`, "true");
  let respond!: (response: Response) => void;
  const post = new Promise<Response>((resolve) => {
    respond = resolve;
  });
  const fetch = vi.fn(() => post);
  vi.stubGlobal("fetch", fetch);
  renderPane("Summaries", store);

  expect(autoRebuildSwitch().checked).toBe(false);
  expect(fetch).not.toHaveBeenCalled();
  fireEvent.click(autoRebuildSwitch());
  expect(fetch).toHaveBeenCalledWith(
    "/api/summaries/auto",
    expect.objectContaining({ method: "POST", body: '{"enabled":true}' }),
  );
  expect(autoRebuildSwitch().checked).toBe(false);
  expect(autoRebuildSwitch().disabled).toBe(true);

  await act(async () => respond(new Response(JSON.stringify(panelFixture), { status: 200 })));
  expect(autoRebuildSwitch().checked).toBe(true);
  expect(autoRebuildSwitch().disabled).toBe(false);
  openPane("Reading");
  openPane("Summaries");
  expect(autoRebuildSwitch().checked).toBe(true);

  act(() => store.set(serverInfoAtom, { ...soloServer }));
  expect(autoRebuildSwitch().checked).toBe(false);
  expect(fetch).toHaveBeenCalledOnce();
});

it("test_summary_switch_keeps_value_when_save_fails", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            error: "config_write",
            message: "Could not save the summaries setting",
          }),
          { status: 500 },
        ),
    ),
  );
  renderPane("Summaries", soloAuthorStore());
  fireEvent.click(autoRebuildSwitch());

  await screen.findByText("Could not save the summaries setting");
  expect(autoRebuildSwitch().checked).toBe(false);
  expect(autoRebuildSwitch().disabled).toBe(false);
});

it("test_summary_switch_locked_when_another_solo_browser_holds_authoring", async () => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  const store = soloAuthorStore();
  store.set(youAtom, { ...soloServer.you, public_id: "fedcba9876543210" });
  renderPane("Summaries", store);
  const toggle = autoRebuildSwitch();
  expect(toggle.disabled).toBe(true);

  await act(async () => fireEvent.click(toggle));
  expect(fetch).not.toHaveBeenCalled();
});

it("Settings shows the summary totals", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(panelFixture), { status: 200 })),
  );
  const store = createStore();
  render(
    <Provider store={store}>
      <TooltipProvider>
        <SummaryFeedHost />
        <SettingsDialog open onOpenChange={() => {}} />
      </TooltipProvider>
    </Provider>,
  );
  openPane("Summaries");
  const dialog = screen.getByRole("dialog", { name: "Settings" });
  expect(within(dialog).getByRole("heading", { name: "Summaries" })).toBeTruthy();

  const totals = await within(dialog).findByRole("region", { name: "Token totals" });
  expect(within(totals).getByText("12,400")).toBeTruthy();
  expect(within(dialog).getByText("Rebuild token totals")).toBeTruthy();
});

it("Settings keeps the heading outline: the panel's h3 sections sit under an h2 Summaries", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(panelFixture), { status: 200 })),
  );
  render(
    <Provider store={createStore()}>
      <TooltipProvider>
        <SummaryFeedHost />
        <SettingsDialog open onOpenChange={() => {}} />
      </TooltipProvider>
    </Provider>,
  );
  openPane("Summaries");
  const dialog = screen.getByRole("dialog", { name: "Settings" });
  expect(within(dialog).getByRole("heading", { name: "Summaries", level: 2 })).toBeTruthy();
  const totals = await within(dialog).findByRole("region", { name: "Token totals" });
  expect(within(totals).getByRole("heading", { level: 3 })).toBeTruthy();
});

it("Settings offers a retry when the summary feed failed", async () => {
  const reload = vi.fn();
  const store = createStore();
  store.set(panelLoadAtom, { status: "error", message: "HTTP 500" });
  store.set(summaryReloadAtom, { reload });
  render(
    <Provider store={store}>
      <SettingsDialog open onOpenChange={() => {}} />
    </Provider>,
  );

  openPane("Summaries");
  const dialog = screen.getByRole("dialog", { name: "Settings" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));

  expect(reload).toHaveBeenCalledOnce();
});
