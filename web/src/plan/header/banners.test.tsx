import { cleanup, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { Banners } from "@/plan/header/banners";
import { serverInfoAtom, stoppingAtom } from "@/plan/state/atoms";

afterEach(cleanup);

function renderBanners(setup: (store: ReturnType<typeof createStore>) => void) {
  const store = createStore();
  setup(store);
  render(
    <Provider store={store}>
      <Banners />
    </Provider>,
  );
}

describe("Banners", () => {
  it("lists each missing prerequisite with its fix in one read-only banner", () => {
    renderBanners((store) => store.set(serverInfoAtom, serverInfoSchema.parse(serverInfoFixture)));
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(screen.getByText(/Claude is not logged in\. Log in to Claude/)).toBeTruthy();
  });

  it("joins each message and fix with one full stop, whatever the message ends with", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, {
        ...serverInfoSchema.parse(serverInfoFixture),
        read_only: [
          { what: "sandbox", message: "bubblewrap is not installed.", fix: "Install bubblewrap" },
          {
            what: "claude_login",
            message: "Claude is not logged in",
            fix: "Run claude auth login",
          },
        ],
      }),
    );
    const banner = screen.getByRole("status");
    expect(banner.textContent).toContain("bubblewrap is not installed. Install bubblewrap");
    expect(banner.textContent).toContain("Claude is not logged in. Run claude auth login");
    expect(banner.textContent).not.toContain("..");
  });

  it("shows a message or fix carrying a bidirectional override as visible text", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, {
        ...serverInfoSchema.parse(serverInfoFixture),
        read_only: [
          { what: "tmux", message: "tmux is unavailable\u202e", fix: "Install tmux\u202e" },
        ],
      }),
    );
    const text = screen.getByText("tmux is unavailable⟨U+202E⟩. Install tmux⟨U+202E⟩.");
    expect(text.style.unicodeBidi).toBe("isolate");
    expect(text.style.direction).toBe("ltr");
    expect(screen.getByRole("status").textContent).not.toContain("\u202e");
  });

  it("warns for the life of the page on a remote bind", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, {
        ...serverInfoSchema.parse(serverInfoFixture),
        remote: true,
        read_only: [],
      }),
    );
    expect(
      screen.getByText(
        /This server is plain HTTP\. Anyone who can see the traffic can read the link/,
      ),
    ).toBeTruthy();
  });

  it("test_shows_only_the_claude_message_on_a_hosted_remote_bind", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, serverInfoSchema.parse({ ...hostedInfoFixture, remote: true })),
    );
    const banner = screen.getByRole("status");
    expect(banner.textContent?.trim()).toBe(hostedInfoFixture.read_only[0]!.message);
    expect(screen.queryByText(/This server is plain HTTP/)).toBeNull();
  });

  it("uses the fixed hosted copy even when the server sends a different message", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, {
        ...serverInfoSchema.parse(hostedInfoFixture),
        read_only: [{ what: "claude_login", message: "Server diagnostic", fix: "Server fix" }],
      }),
    );
    expect(screen.getByRole("status").textContent?.trim()).toBe(
      "Claude is not available on this planner. Contact your administrator.",
    );
  });

  it("test_warns_about_the_open_planner_without_a_dismiss_control", () => {
    renderBanners((store) =>
      store.set(
        serverInfoAtom,
        serverInfoSchema.parse({
          ...hostedInfoFixture,
          read_only: [],
          hosted: { ...hostedInfoFixture.hosted, open: true },
        }),
      ),
    );
    expect(screen.getByRole("status").textContent).toBe(
      "Open planner: anyone with this address can join under any name.",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("announces stopping", () => {
    renderBanners((store) => store.set(stoppingAtom, true));
    expect(screen.getByText("loom plan is stopping.")).toBeTruthy();
  });

  it("announces stopping once when the server snapshot says so", () => {
    renderBanners((store) =>
      store.set(serverInfoAtom, {
        ...serverInfoSchema.parse(serverInfoFixture),
        read_only: [],
        stopping: true,
      }),
    );
    expect(screen.getAllByText("loom plan is stopping.")).toHaveLength(1);
  });

  it.each(["socket event", "server snapshot"])("test_shows_hosted_restart_from_%s", (source) => {
    renderBanners((store) => {
      store.set(
        serverInfoAtom,
        serverInfoSchema.parse({
          ...hostedInfoFixture,
          read_only: [],
          stopping: source === "server snapshot",
        }),
      );
      store.set(stoppingAtom, source === "socket event");
    });

    expect(screen.getByRole("status").textContent).toBe("The planner is restarting");
  });
});
