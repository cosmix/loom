import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { Passage } from "@/plan/history/api";
import { CLAUDE_COLOUR } from "@/plan/live/hue";
import { personColour } from "@/plan/live/presence-atoms";

import { DiffView } from "./diff-view";

const ada = { kind: "person", id: "ada", name: "Ada" } as const;
const claude = { kind: "claude", chat: "c1" } as const;

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("places identity colours on the correct blocks after non-ASCII text", async () => {
  const passages: Passage[] = [
    { block: 0, before: [0, 0], after: [0, 7], author: ada },
    { block: 1, before: [0, 0], after: [9, 10], author: claude },
  ];
  render(
    <DiffView before="" after={"😀Cé\n\nx"} path="doc/a.md" feature="demo" passages={passages} />,
  );
  const adaMark = await screen.findByRole("button", {
    name: "Change attribution",
    description: "Ada",
  });
  const claudeMark = screen.getByRole("button", {
    name: "Change attribution",
    description: "Claude",
  });
  expect(adaMark.closest("[data-diff-block]")?.textContent).toContain("😀Cé");
  expect(claudeMark.closest("[data-diff-block]")?.textContent).toContain("x");
  expect(adaMark.style.getPropertyValue("--history-author-colour")).toBe(
    personColour("demo", "ada"),
  );
  expect(claudeMark.style.getPropertyValue("--history-author-colour")).toBe(CLAUDE_COLOUR);
  fireEvent.pointerEnter(adaMark.parentElement!);
  expect(screen.getByRole("tooltip").textContent).toBe("Ada");
  fireEvent.pointerLeave(adaMark.parentElement!);
  fireEvent.click(claudeMark);
  expect(screen.getByRole("tooltip").textContent).toBe("Claude");
});

it("shows the removed text with contributors and passes the original passage to the menu action", async () => {
  const passage: Passage = { block: 0, before: [7, 11], after: [5, 5] };
  const onRevert = vi.fn();
  render(
    <DiffView
      before={"Café\n\nGone"}
      after="Café"
      path="doc/a.md"
      passages={[passage]}
      contributors={[ada, claude]}
      onRevert={onRevert}
    />,
  );
  const mark = await screen.findByRole("button", { description: "Removed · Ada" });
  const removed = mark.closest<HTMLElement>('[data-diff-block="removed"]')!;
  expect(removed.querySelector("del")?.textContent).toContain("Gone");
  expect(within(removed).getByRole("button", { description: "Removed · Claude" })).toBeTruthy();
  const menu = within(removed).getByRole("button", { name: "Block actions" });
  fireEvent.keyDown(menu, { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name: "Revert this block" }));
  expect(onRevert).toHaveBeenCalledWith(passage, menu);
});
