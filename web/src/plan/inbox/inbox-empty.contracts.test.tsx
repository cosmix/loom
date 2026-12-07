import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import { InboxControl } from "./inbox-control";

const CONTROLS =
  "button, select, option, input, [role=option], [role=tab], [role=radio], [role=combobox], [role=listbox], [role=menuitem]";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("inbox_empty_state_explains_what_arrives_here", async () => {
  const summary = { unread: 0, waiting: [], per_feature: [], chat_mentions: [] };
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ items: [], total: 0, summary, read_period_days: 30 })),
  );
  render(
    <Provider store={createStore()}>
      <InboxControl />
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Inbox" }));
  const heading = await screen.findByText("Your inbox is empty.");
  const popover = screen.getByRole("dialog", { name: "Inbox" });
  expect(popover.contains(heading)).toBe(true);
  // The filters already name the kinds, so the explanation is read from the popover's
  // text with every control left out.
  const prose = popover.cloneNode(true) as HTMLElement;
  for (const control of prose.querySelectorAll(CONTROLS)) control.remove();
  const text = prose.textContent ?? "";
  expect(text).toMatch(/mention/i);
  expect(text).toMatch(/repl/i);
  expect(text).toMatch(/review request/i);
  expect(text).toMatch(/prompt/i);
});
