import { expect, it } from "vitest";

import { DOCK_FROM_REM, maxShownRem, PANEL_VARS, shownRem } from "./panel-width";
import { DESKTOP } from "./sheet-state";

const rem = (px: number) => px / 16;

it.each([
  [2560, 40],
  [1920, 40],
  [1728, 40],
  [1616, 40],
  [1536, 35],
  [1440, 29],
  [1366, 24.375],
  [1296, 20],
])("a %dpx window shows the panel at %d rem", (px, shown) => {
  expect(shownRem(40, rem(px))).toBe(shown);
});

it("the docked panel is never under 20rem and never over what was chosen", () => {
  expect(shownRem(40, rem(1000))).toBe(20);
  expect(shownRem(26, rem(1920))).toBe(26);
  expect(maxShownRem(rem(1000))).toBe(20);
  expect(maxShownRem(rem(3000))).toBe(40);
});

it("docks exactly where the least panel and the least document fit", () => {
  expect(DOCK_FROM_REM).toBe(81);
  expect(DESKTOP).toBe("(min-width: 81rem)");
  expect(PANEL_VARS).toMatchObject({ "--chat-doc-min": "61rem", "--chat-min": "20rem" });
});
