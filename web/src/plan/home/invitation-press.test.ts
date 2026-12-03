import { expect, it } from "vitest";

import designSheet from "@/plan/ui/design.css?raw";

import homeSheet from "./home.css?raw";

// The invitation's link stretches its ::after over the whole card. A transform or translate on
// the pressed link makes the link the containing block of that ::after, so a press that starts on
// the card ends outside the link and no click reaches it.

function pressedRuleBody(sheet: string, selector: string): string | null {
  const bare = sheet.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const block of bare.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (block[1]!.split(",").some((entry) => entry.trim() === selector)) return block[2]!;
  }
  return null;
}

it("the planner's buttons move when pressed", () => {
  expect(pressedRuleBody(designSheet, ".plan-button:where(:active)")).toMatch(
    /transform\s*:\s*translateY/,
  );
});

it("a pressed invitation link stays still, so the whole card stays its hit area", () => {
  const body = pressedRuleBody(homeSheet, "a.invitation__cta:active");
  expect(body).toMatch(/transform\s*:\s*none/);
  expect(body).toMatch(/(^|[\s;])translate\s*:\s*none/);
});
