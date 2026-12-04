import { cleanup, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { connectionAtom, serverInfoAtom } from "@/plan/state/atoms";
import { Unauthorized } from "@/plan/unauthorized";

afterEach(cleanup);

function text(everOpen: boolean): string {
  const store = createStore();
  store.set(connectionAtom, { phase: "unauthorized", lastMessageAt: null, everOpen });
  const { container } = render(
    <Provider store={store}>
      <Unauthorized />
    </Provider>,
  );
  return (container.textContent ?? "").replace(/\s+/g, " ");
}

describe("Unauthorized", () => {
  it("moves focus to the heading so a mid-session 401 is announced", () => {
    text(true);
    const heading = screen.getByRole("heading", { name: "Sign in required" });
    expect(heading.getAttribute("tabindex")).toBe("-1");
    expect(document.activeElement).toBe(heading);
  });

  it("shows only the section 12 wording on a first visit", () => {
    const shown = text(false);
    expect(shown).toContain(
      "Open the link loom plan printed. Running loom plan again in this project prints it.",
    );
    expect(shown).not.toContain("restarted");
  });

  it("leads with the restart sentence when the page was connected", () => {
    const shown = text(true);
    expect(shown).toContain("loom plan restarted. Open the URL it printed in the terminal.");
    expect(shown.indexOf("restarted")).toBeLessThan(shown.indexOf("Open the link"));
    expect(shown).toContain("Running loom plan again in this project prints it.");
  });

  it("uses the hosted sign-in screen for a generic 401 after connecting", () => {
    const store = createStore();
    store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfoFixture));
    store.set(connectionAtom, { phase: "unauthorized", lastMessageAt: null, everOpen: true });
    const { container } = render(
      <Provider store={store}>
        <Unauthorized />
      </Provider>,
    );

    const heading = screen.getByRole("heading", { name: "You are not signed in." });
    expect(document.activeElement).toBe(heading);
    const origin = window.location.origin;
    expect(
      screen.getByRole("link", { name: `Open ${origin} to sign in.` }).getAttribute("href"),
    ).toBe(origin);
    expect(container.textContent).not.toContain("loom plan");
  });
});
