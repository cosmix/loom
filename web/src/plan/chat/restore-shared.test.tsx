import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { mount, path, respond, resetNet, turn } from "./turn-footer-kit";

const second = "doc/product/demo/section_03.md";
const note = "Another chat's turn ran while this file changed. Restore is not available for it.";

beforeEach(() => {
  resetNet();
  vi.stubGlobal(
    "fetch",
    vi.fn((input: RequestInfo | URL) => {
      const url = new URL(String(input), "http://localhost");
      if (url.pathname !== "/api/turn-sections") return respond(input);
      return Promise.resolve(
        Response.json({
          turn: "t2",
          files: [
            { path, anchors: [], shared: true },
            { path: second, anchors: [] },
          ],
        }),
      );
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("a file two chats changed at once offers no restore", async () => {
  mount(
    turn({
      changed_files: [path, second].map((p) => ({ path: p, before_hash: "before", by_tool: true })),
    }),
  );

  const sharedRow = (await screen.findByText(note)).closest("li") as HTMLElement;
  expect(within(sharedRow).queryByRole("button", { name: "Restore" })).toBeNull();

  const otherRow = screen.getByText("section_03.md").closest("li") as HTMLElement;
  expect(await within(otherRow).findByRole("button", { name: "Restore" })).toBeTruthy();
  expect(screen.getAllByText(note)).toHaveLength(1);
  expect(screen.queryByRole("button", { name: "Restore all" })).toBeNull();
});
