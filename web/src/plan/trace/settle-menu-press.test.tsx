import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import designSheet from "@/plan/ui/design.css?raw";

import settleSheet from "./trace-settle.css?raw";
import { StateMenuItem, StateMenuList } from "./state-menu";

// A menu item's hit area is its button's absolute ::after, stretched over the whole item. A
// transform on the pressed button makes the button the containing block of that ::after, so the
// hit area shrinks to the verb's line on the press, and a press that started on the note or the
// padding ends outside the button: no click, only the verb nudged by a pixel.

afterEach(cleanup);

/** The declaration blocks of `sheet`, each as its comma-split selectors and its body. */
function rules(sheet: string): { selectors: string[]; body: string }[] {
  const bare = sheet.replace(/\/\*[\s\S]*?\*\//g, "");
  return Array.from(bare.matchAll(/([^{}]+)\{([^{}]*)\}/g)).map((block) => ({
    selectors: block[1]!.split(",").map((entry) => entry.trim()),
    body: block[2]!,
  }));
}

/** The selectors of `sheet` that give a pressed element `transform`, `:active` taken off. */
function pressedTransforms(sheet: string, value: RegExp): string[] {
  return rules(sheet)
    .filter((rule) => value.test(rule.body))
    .flatMap((rule) => rule.selectors)
    .filter((selector) => selector.includes(":active"))
    .map((selector) => selector.replace(/:where\(:active\)|:active/g, ""));
}

function matchesAny(element: Element, selectors: string[]): boolean {
  return selectors.some((selector) => {
    try {
      return element.matches(selector);
    } catch {
      return false;
    }
  });
}

function menuItemButton(): HTMLElement {
  render(
    <div data-loom-plan="">
      <StateMenuList>
        <StateMenuItem label="Settle this version" note="Records the text." onChoose={() => {}} />
      </StateMenuList>
    </div>,
  );
  return screen.getByRole("button", { name: "Settle this version" });
}

it("the planner's buttons move when pressed, which is what a menu item must not do", () => {
  const button = menuItemButton();
  expect(matchesAny(button, pressedTransforms(designSheet, /transform\s*:\s*translateY/))).toBe(
    true,
  );
});

it("a pressed menu item keeps its button untransformed, so the whole item stays its hit area", () => {
  const button = menuItemButton();
  expect(matchesAny(button, pressedTransforms(settleSheet, /transform\s*:\s*none/))).toBe(true);
});

// Tailwind v4's `translate-y-*` sets the `translate` property, which `transform: none` leaves on.
it("a pressed menu item also drops Button's own translate nudge", () => {
  const button = menuItemButton();
  expect(button.className).toMatch(/active:\S*translate-y/);
  expect(matchesAny(button, pressedTransforms(settleSheet, /(^|[\s;])translate\s*:\s*none/))).toBe(
    true,
  );
});
