import { cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { configResponseSchema } from "@/api/config";
import { entry, fakeClient, renderAt, snapshot } from "@/test/settings-kit";

const FIGURE = "gate jobs waited 312 s for a slot over 18 jobs in the last 3 plans of project demo";
const originalMatchMedia = window.matchMedia;

/// The snapshot passes through the wire schema first, so a schema that
/// strips `figure` leaves the dialog nothing to render.
function figureClient() {
  const data = snapshot();
  const figured = {
    ...entry({
      name: "ceilings.check_commands",
      kind: { type: "number" },
      scopes: ["user", "project"],
      default: 4,
      user: { value: 4, set: false },
      project: { value: 4, set: false },
      effective: { value: 4, source: "default" },
    }),
    figure: FIGURE,
  };
  data.entries.push(figured);
  return fakeClient(configResponseSchema.parse(data)).client;
}

function forcePhoneWidth() {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: (query: string) => ({
      matches: query === "(max-width: 699px)",
      media: query,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    }),
  });
}

async function figureTexts(container: string) {
  await screen.findByText("check_commands", { selector: ".settings-key-name" });
  return {
    everywhere: Array.from(
      document.querySelectorAll(".settings-figure"),
      (node) => node.textContent,
    ),
    within: Array.from(
      document.querySelectorAll(`${container} .settings-figure`),
      (node) => node.textContent,
    ),
  };
}

/// The figure found inside the closest `selector` ancestor of the key label.
function figureInside(selector: string) {
  const label = screen.getByText("check_commands", { selector: ".settings-key-name" });
  return label.closest(selector)?.querySelector(".settings-figure")?.textContent;
}

afterEach(() => {
  cleanup();
  Object.defineProperty(window, "matchMedia", { configurable: true, value: originalMatchMedia });
});

describe("settings waiting figure", () => {
  it("keeps the figure through the schema and renders it at both widths", async () => {
    renderAt("?settings=1", figureClient());
    const table = await figureTexts("td.settings-key");
    expect(table.everywhere).toEqual([FIGURE]);
    expect(table.within).toEqual([FIGURE]);
    expect(figureInside("td.settings-key")).toBe(FIGURE);
    expect(document.querySelector("table")).toBeTruthy();
    cleanup();

    forcePhoneWidth();
    renderAt("?settings=1", figureClient());
    const cards = await figureTexts(".settings-card-h");
    expect(cards.everywhere).toEqual([FIGURE]);
    expect(cards.within).toEqual([FIGURE]);
    expect(figureInside(".settings-card-h")).toBe(FIGURE);
    expect(document.querySelector("table")).toBeNull();
  });
});
