import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactNode } from "react";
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

function renderedText(node: ReactNode): string {
  const { container, unmount } = render(<MemoryRouter>{node}</MemoryRouter>);
  const text = container.textContent ?? "";
  unmount();
  return text;
}

/** Everything a reader of the topic sees: its strings, scene notes and rendered scenes or body. */
function topicText(topic: PlannerHelpTopic): string {
  const parts = [topic.label, topic.description, topic.intro, ...(topic.tips ?? [])];
  for (const scene of topic.scenes) {
    parts.push(scene.title, ...scene.notes.map((note) => note.text));
    parts.push(renderedText(<scene.Scene />));
  }
  if (topic.Body) {
    const { Body } = topic;
    parts.push(renderedText(<Body />));
  }
  return parts.join("\n");
}

it("describes sorted findings and drops the deleted board from every topic", () => {
  const findings = PLANNER_HELP_TOPICS.find((topic) => topic.id === "findings");
  expect(findings).toBeDefined();

  const text = topicText(findings!);
  expect(text).toContain("Discuss in chat");
  expect(text).toContain("Plan a fix");
  expect(text).toContain("Closed by Claude");
  expect(text).toContain("Resolves:");

  for (const topic of PLANNER_HELP_TOPICS) {
    const all = topicText(topic);
    expect(all, topic.id).not.toContain("Verify with Claude");
    expect(all, topic.id).not.toContain("Address the findings");
    expect(all, topic.id).not.toContain("To verify");
  }

  render(<PlannerHelpDialog open onOpenChange={vi.fn()} />);
  const search = screen.getByRole<HTMLInputElement>("searchbox", { name: "Search help" });
  fireEvent.change(search, { target: { value: "sort" } });

  const nav = within(screen.getByRole("navigation", { name: "Help topics" }));
  expect(nav.getByRole("button", { name: new RegExp(findings!.label) })).toBeTruthy();
});
