import { cleanup, render } from "@testing-library/react";
import { Provider } from "jotai/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { FEATURES_SCENES, FeaturesHomeScene } from "@/plan/help/features-scene";
import { samplePath } from "@/plan/help/sample";
import { serverInfoAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";

beforeEach(() => {
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("Help must not request live data")));
  vi.stubGlobal("WebSocket", vi.fn());
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, docs_root: "my.docs" }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  store.set(serverInfoAtom, null);
});

it("builds sample paths under the live docs root", () => {
  expect(samplePath("plans/PLAN-a.md")).toBe("my.docs/plans/PLAN-a.md");
});

it("names the live docs root and still finds every pinned element", () => {
  const { container } = render(
    <Provider store={store}>
      <FeaturesHomeScene />
    </Provider>,
  );

  expect(container.textContent).toContain("my.docs/ in this repository");
  for (const { target } of FEATURES_SCENES[0]!.notes) {
    const selectors = typeof target === "string" ? [target] : target;
    for (const selector of selectors) {
      expect(container.querySelector(selector), selector).not.toBeNull();
    }
  }
});
