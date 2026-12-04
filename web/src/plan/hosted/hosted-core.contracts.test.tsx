import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { Banners } from "@/plan/header/banners";
import { PlanHeader } from "@/plan/header/header";
import { authoringAtom, canAuthorAtom } from "@/plan/state/atoms";

import {
  autoPosts,
  autoRebuildSwitch,
  CLAUDE_UNAVAILABLE_MESSAGE,
  connectFakeSocket,
  desktopMedia,
  disposeSockets,
  expectNoShareControl,
  headerStore,
  holderStore,
  hostedHello,
  hostedInfo,
  openAutoRebuildSwitch,
  PLAIN_HTTP_BANNER,
  renderAt,
  renderShell,
  soloInfo,
  storeWithServer,
  stubPlannerFetch,
  textOf,
} from "./hosted-core-contracts-kit";

// The panel's desktop region, without its socket and transcript; the dock decides where it mounts.
vi.mock("@/plan/chat/panel", async (original) => ({
  ...(await original<typeof import("@/plan/chat/panel")>()),
  ChatPanel: () => <aside aria-label="Chat" />,
  ChatRegistrations: () => null,
}));

const SOLO_AUTO_KEY = "loom-plan:example-1234:auto-rebuild-summaries";

beforeEach(() => localStorage.clear());

afterEach(() => {
  disposeSockets();
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function header() {
  return <PlanHeader onOpenSettings={() => {}} onOpenHelp={() => {}} />;
}

function renderBanners(store: ReturnType<typeof storeWithServer>) {
  return render(
    <Provider store={store}>
      <Banners />
    </Provider>,
  );
}

async function expectHostedSwitchLocked() {
  const calls = stubPlannerFetch();
  renderShell(storeWithServer(hostedInfo({ summaries_auto: false })), "/");
  const locked = openAutoRebuildSwitch();
  expect(locked.disabled).toBe(true);
  expect(locked.checked).toBe(false);
  expect(screen.getByText(/Set by your operator/)).toBeTruthy();
  fireEvent.click(locked);
  await act(async () => {});
  expect(autoPosts(calls)).toHaveLength(0);
}

// A stored browser preference of "true" must not show: the server's answer is the row's state.
async function expectSoloSwitchFollowsServer() {
  localStorage.setItem(SOLO_AUTO_KEY, "true");
  const calls = stubPlannerFetch();
  renderShell(holderStore(soloInfo({ read_only: [], summaries_auto: false })), "/");
  const row = openAutoRebuildSwitch();
  expect(row.disabled).toBe(false);
  expect(row.checked).toBe(false);
  expect(autoPosts(calls)).toHaveLength(0);

  fireEvent.click(row);

  await waitFor(() => expect(autoRebuildSwitch().checked).toBe(true));
  expect(autoPosts(calls)).toEqual([
    { path: "/api/summaries/auto", method: "POST", body: '{"enabled":true}' },
  ]);
}

describe("hosted planner contracts", () => {
  it("share-control-gone-in-solo", async () => {
    desktopMedia();
    renderAt("/f/demo", header(), headerStore(soloInfo()));
    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
    expectNoShareControl();
    cleanup();
    vi.restoreAllMocks();

    // Without the desktop query the header is narrow: everything sits behind More.
    renderAt("/f/demo", header(), headerStore(soloInfo()));
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    const menu = await screen.findByRole("dialog", { name: "More" });
    expect(within(menu).getByRole("button", { name: "Settings" })).toBeTruthy();
    expectNoShareControl();
  });

  it("signed-out-frame-replaces-shell", async () => {
    desktopMedia();
    const info = hostedInfo();
    const store = storeWithServer(info);
    stubPlannerFetch(info);
    const { container } = renderShell(store, "/f/alpha");
    const socket = await connectFakeSocket(store);
    await act(async () => {
      socket.open();
      socket.receiveJson(hostedHello(info));
    });
    expect(textOf(container)).toContain("alpha");
    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();

    await act(async () => socket.receiveJson({ type: "signed_out" }));

    expect(screen.getByText("You are not signed in.")).toBeTruthy();
    expect(textOf(container)).not.toContain("alpha");
    expect(screen.queryByRole("button", { name: "More" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
  });

  it("hosted-read-only-keeps-authoring", () => {
    const info = hostedInfo();
    const hosted = storeWithServer({
      ...info,
      hosted: { ...info.hosted!, level: "owner" },
    });
    hosted.set(authoringAtom, { holder: null });
    const solo = storeWithServer(soloInfo());
    solo.set(authoringAtom, { holder: null });

    expect(solo.get(canAuthorAtom)).toBe(false);
    expect(hosted.get(canAuthorAtom)).toBe(true);
  });

  it("summaries-switch-read-only-when-hosted", async () => {
    desktopMedia();
    await expectHostedSwitchLocked();
    cleanup();
    vi.unstubAllGlobals();
    await expectSoloSwitchFollowsServer();
  });

  it("hosted-hides-plain-http-banner", () => {
    renderBanners(storeWithServer(hostedInfo({ remote: true })));
    expect(screen.queryByText(PLAIN_HTTP_BANNER)).toBeNull();
    const banners = screen.getAllByRole("status");
    expect(banners).toHaveLength(1);
    expect(textOf(banners[0]!)).toBe(CLAUDE_UNAVAILABLE_MESSAGE);
    cleanup();

    renderBanners(storeWithServer(soloInfo({ remote: true, read_only: [] })));
    expect(screen.getByText(PLAIN_HTTP_BANNER)).toBeTruthy();
  });
});
