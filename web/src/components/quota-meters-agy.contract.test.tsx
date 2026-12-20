import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { quotaSnapshotSchema, type QuotaSnapshot } from "@/api/schema";
import { quotaLeftSchema } from "@/api/token-schema";
import { QuotaMeters } from "@/components/quota-meters";
import { TooltipProvider } from "@/components/ui/tooltip";

// Contract: agy draws its own meter group once it has a reading, never a
// "no reading" ghost, and the token schema accepts an agy time-left entry.

const NOW_SECS = 1788523200;

const agyReading = {
  observed_at: 1788523140,
  windows: [
    { kind: "five-hour", used_percent: 22, resets_at: 1788535800 },
    { kind: "seven-day", used_percent: 54, resets_at: 1788998400 },
  ],
  plan: null,
  error: null,
};

const claudeReading = {
  observed_at: NOW_SECS,
  windows: [
    { kind: "five-hour", used_percent: 48, resets_at: 1788531180 },
    { kind: "seven-day", used_percent: 31, resets_at: 1788876000 },
  ],
  plan: null,
  error: null,
};

function renderMeters(quota: QuotaSnapshot) {
  return render(
    <TooltipProvider>
      <QuotaMeters snapshot={quota} nowSecs={NOW_SECS} />
    </TooltipProvider>,
  );
}

afterEach(() => {
  cleanup();
});

it("web-agy-group-renders", () => {
  const quota = quotaSnapshotSchema.parse({
    claude: null,
    codex: null,
    agy: agyReading,
  });
  renderMeters(quota);

  expect(
    screen.getByRole("img", {
      name: "agy 5h window 22% used, resets in 3h30m",
    }),
  ).toBeTruthy();
  expect(screen.getByRole("img", { name: "Claude limits: no reading" })).toBeTruthy();
  expect(screen.getByRole("img", { name: "Codex limits: no reading" })).toBeTruthy();
  expect(() =>
    quotaLeftSchema.parse({
      provider: "agy",
      minutes_left: 30,
      lasts_to_reset: false,
    }),
  ).not.toThrow();
});

it("web-agy-never-ghosts", () => {
  // The schema declares agy as optional: a snapshot without the key parses
  // and reads as no agy reading.
  expect(Object.keys(quotaSnapshotSchema.shape)).toContain("agy");
  const quota = quotaSnapshotSchema.parse({
    claude: claudeReading,
    codex: null,
  });
  expect(quota.agy ?? null).toBeNull();
  const { container } = renderMeters(quota);

  expect(screen.getByRole("img", { name: "Codex limits: no reading" })).toBeTruthy();
  expect(container.textContent ?? "").not.toMatch(/agy/i);
  for (const element of Array.from(container.querySelectorAll("*"))) {
    const name = element.getAttribute("aria-label") ?? "";
    expect(name, "an accessible name mentions agy").not.toMatch(/agy/i);
  }
});
