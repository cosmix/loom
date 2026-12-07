import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { PersonCardScene, TOGETHER_SCENES, TOGETHER_TIPS, TogetherHelp } from "./together-help";

beforeEach(() => {
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("Help must not request live data")));
  vi.stubGlobal("WebSocket", vi.fn());
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("rings exactly one element per note in the person card", () => {
  const { container } = render(<PersonCardScene />);
  const [scene] = TOGETHER_SCENES;
  expect(container.querySelector("[data-loom-plan][inert]")).not.toBeNull();
  expect(scene!.notes.length).toBeGreaterThanOrEqual(3);
  expect(scene!.notes.length).toBeLessThanOrEqual(6);
  for (const { target, text } of scene!.notes) {
    const selectors = typeof target === "string" ? [target] : target;
    const matched = new Set(
      selectors.flatMap((selector) => [...container.querySelectorAll(selector)]),
    );
    expect(matched.size, selectors.join(", ")).toBe(1);
    expect(text).toMatch(/^[^.!?]+[.!?]$/u);
  }
});

it("draws the card's three actions with the labels of the real menu", () => {
  const { container } = render(<PersonCardScene />);
  const items = [...container.querySelectorAll(".people-card-item")].map(
    (item) => item.textContent,
  );
  expect(items).toEqual(["Go to", "Follow", "Mention in chat"]);
});

it("names the words the hosted screens use, without live data", () => {
  render(<TogetherHelp />);
  for (const title of [
    "People",
    "Pointers and following",
    "Chats and files",
    "Comments, reviews and the inbox",
    "Versions, roles and limits",
  ]) {
    expect(screen.getByRole("heading", { name: title })).toBeTruthy();
  }
  for (const name of ["Share my pointer", "Show others' pointers", "@claude", "Request review"]) {
    expect(screen.getAllByText(name).length).toBeGreaterThan(0);
  }
  expect(document.body.textContent).not.toMatch(/to Claude switch|switch is on/i);
  expect(document.body.textContent).toContain("Upload from your computer");
  expect(document.body.textContent).toContain("Attach a project document");
  expect(globalThis.fetch).not.toHaveBeenCalled();
  expect(globalThis.WebSocket).not.toHaveBeenCalled();
});

it("keeps each tip to one sentence", () => {
  expect(TOGETHER_TIPS.length).toBeGreaterThanOrEqual(1);
  for (const tip of TOGETHER_TIPS) expect(tip).toMatch(/^[^.!?]+[.!?]$/u);
});
