import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { PlannerHelpDialog } from "@/plan/help/help-dialog";
import { PLANNER_HELP_TOPICS, type PlannerHelpTopic } from "./topics";

beforeEach(() => {
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("Help must not request live data")));
  vi.stubGlobal("WebSocket", vi.fn());
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    matches: query.startsWith("(min-width"),
    media: query,
    onchange: null,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
    dispatchEvent: () => false,
  }));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** Everything a reader of the topic sees: its strings, scene notes and rendered scenes or body. */
function topicText(topic: PlannerHelpTopic): string {
  const parts = [topic.label, topic.description, topic.intro, ...(topic.tips ?? [])];
  for (const scene of topic.scenes) {
    parts.push(scene.title, ...scene.notes.map((note) => note.text));
    const { container, unmount } = render(
      <MemoryRouter>
        <scene.Scene />
      </MemoryRouter>,
    );
    parts.push(container.textContent ?? "");
    unmount();
  }
  if (topic.Body) {
    const { Body } = topic;
    const { container, unmount } = render(
      <MemoryRouter>
        <Body />
      </MemoryRouter>,
    );
    parts.push(container.textContent ?? "");
    unmount();
  }
  return parts.join("\n");
}

it("gives hosted planners a Working together topic right after Chat and sessions", () => {
  const index = PLANNER_HELP_TOPICS.findIndex((topic) => topic.id === "together");
  expect(index).toBeGreaterThan(0);
  const topic = PLANNER_HELP_TOPICS[index]!;
  expect(topic.label).toBe("Working together");
  expect(PLANNER_HELP_TOPICS[index - 1]!.label).toBe("Chat and sessions");

  const text = topicText(topic);
  expect(text).toMatch(/nickname/i);
  expect(text).toContain("Follow");
  expect(text).toContain("Mention in chat");
  expect(text).toContain("to Claude");
  expect(text).toContain("Request review");
  expect(text).toMatch(/inbox/i);
  expect(text).toContain("Upload from your computer");
});

it("lists Working together when the help search reads follow", () => {
  render(<PlannerHelpDialog open onOpenChange={vi.fn()} />);
  const search = screen.getByRole<HTMLInputElement>("searchbox", { name: "Search help" });

  fireEvent.change(search, { target: { value: "follow" } });

  const nav = within(screen.getByRole("navigation", { name: "Help topics" }));
  expect(nav.getByRole("button", { name: /Working together/ })).toBeTruthy();
});
