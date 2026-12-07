import { expect, it } from "vitest";

import { devicePixel, watchDevicePixel } from "@/lib/device-pixel";

it("gives one device pixel as a CSS length, and one CSS pixel for a ratio it cannot use", () => {
  expect(devicePixel(1)).toBe("1px");
  expect(devicePixel(1.25)).toBe("0.8px");
  expect(devicePixel(2)).toBe("0.5px");
  expect(devicePixel(0)).toBe("1px");
  expect(devicePixel(Number.NaN)).toBe("1px");
});

it("sets the root's device pixel and follows a change of ratio", () => {
  const listeners: Array<() => void> = [];
  const queries: string[] = [];
  const view = {
    document,
    devicePixelRatio: 1.25,
    matchMedia: (query: string) => {
      queries.push(query);
      return { addEventListener: (_: string, listener: () => void) => listeners.push(listener) };
    },
  };

  watchDevicePixel(view as unknown as Window);

  const root = document.documentElement.style;
  expect(root.getPropertyValue("--device-px")).toBe("0.8px");
  expect(queries).toEqual(["(resolution: 1.25dppx)"]);

  view.devicePixelRatio = 2;
  listeners[0]!();

  expect(root.getPropertyValue("--device-px")).toBe("0.5px");
  expect(queries).toEqual(["(resolution: 1.25dppx)", "(resolution: 2dppx)"]);
});
