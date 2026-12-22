import { cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { configResponseSchema, type ConfigEntry } from "@/api/config";
import { entry, fakeClient, renderAt, snapshot } from "@/test/settings-kit";

const FIGURE =
  "gate jobs waited 312 s for a slot over 41 jobs in the last 20 plans of project demo";
const NOTE = "override set in project config";
const originalMatchMedia = window.matchMedia;

function ceilingEntry(extra: Partial<ConfigEntry> = {}): ConfigEntry {
  return entry({
    name: "ceilings.check_commands",
    kind: { type: "number" },
    scopes: ["user", "project"],
    default: 4,
    user: { value: 4, set: false },
    project: { value: 4, set: false },
    effective: { value: 4, source: "default" },
    ...extra,
  });
}

function clientWithCeiling(extra: Partial<ConfigEntry> = {}) {
  const data = snapshot();
  data.entries.push(ceilingEntry(extra));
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

function documentOrder(container: Element | null, first: string, second: string): [number, number] {
  if (!container) return [-1, -1];
  const nodes = Array.from(container.querySelectorAll(`${first}, ${second}`));
  return [
    nodes.findIndex((node) => node.matches(first)),
    nodes.findIndex((node) => node.matches(second)),
  ];
}

afterEach(() => {
  cleanup();
  Object.defineProperty(window, "matchMedia", { configurable: true, value: originalMatchMedia });
});

describe("settings figure", () => {
  it("renders the figure under the help in the lanes table", async () => {
    renderAt("?settings=1", clientWithCeiling({ figure: FIGURE }));
    const label = await screen.findByText("check_commands", { selector: ".settings-key-name" });
    const cell = label.closest("td.settings-key");
    expect(cell).toBeTruthy();
    expect(cell?.querySelector(".settings-figure")?.textContent).toBe(FIGURE);
    const [helpIndex, figureIndex] = documentOrder(cell, "span.settings-help", ".settings-figure");
    expect(helpIndex).toBeGreaterThanOrEqual(0);
    expect(figureIndex).toBeGreaterThan(helpIndex);
  });

  it("renders the figure in the phone cards", async () => {
    forcePhoneWidth();
    renderAt("?settings=1", clientWithCeiling({ figure: FIGURE }));
    const label = await screen.findByText("check_commands", { selector: ".settings-key-name" });
    const header = label.closest(".settings-card-h");
    expect(header).toBeTruthy();
    expect(header?.querySelector(".settings-figure")?.textContent).toBe(FIGURE);
    expect(document.querySelector(".settings-cards")).toBeTruthy();
  });

  it("renders figure and note in that order when both exist", async () => {
    renderAt("?settings=1", clientWithCeiling({ figure: FIGURE, note: NOTE }));
    const label = await screen.findByText("check_commands", { selector: ".settings-key-name" });
    const cell = label.closest("td.settings-key");
    expect(cell?.querySelector(".settings-figure")?.textContent).toBe(FIGURE);
    expect(cell?.querySelector(".settings-note")?.textContent).toBe(NOTE);
    const [tableFigure, tableNote] = documentOrder(cell, ".settings-figure", ".settings-note");
    expect(tableFigure).toBeGreaterThanOrEqual(0);
    expect(tableNote).toBeGreaterThan(tableFigure);
    cleanup();

    forcePhoneWidth();
    renderAt("?settings=1", clientWithCeiling({ figure: FIGURE, note: NOTE }));
    const cardLabel = await screen.findByText("check_commands", {
      selector: ".settings-key-name",
    });
    const header = cardLabel.closest(".settings-card-h");
    expect(header?.querySelector(".settings-figure")?.textContent).toBe(FIGURE);
    expect(header?.querySelector(".settings-note")?.textContent).toBe(NOTE);
    const [cardFigure, cardNote] = documentOrder(header, ".settings-figure", ".settings-note");
    expect(cardFigure).toBeGreaterThanOrEqual(0);
    expect(cardNote).toBeGreaterThan(cardFigure);
  });

  it("renders no figure element for an entry without one", async () => {
    renderAt("?settings=1", clientWithCeiling());
    await screen.findByText("check_commands", { selector: ".settings-key-name" });
    expect(document.querySelectorAll(".settings-figure")).toHaveLength(0);
    cleanup();

    forcePhoneWidth();
    renderAt("?settings=1", clientWithCeiling());
    await screen.findByText("check_commands", { selector: ".settings-key-name" });
    expect(document.querySelectorAll(".settings-figure")).toHaveLength(0);
  });
});
