import { cleanup, render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it } from "vitest";

import { diffBlocks } from "./block-diff";
import { RenderedDiff } from "./rendered-diff";

afterEach(cleanup);

function renderDiff(before: string, after: string) {
  return render(
    <Provider store={createStore()}>
      <MemoryRouter>
        <RenderedDiff blocks={diffBlocks(before, after)} path="doc/plans/example.md" />
      </MemoryRouter>
    </Provider>,
  );
}

const sideOf = (side: string): Element =>
  document.querySelector(`[data-diff-side="${side}"]`) as Element;

const wordsIn = (element: Element): string[] =>
  [...element.querySelectorAll(".diff-word")].map((word) => word.textContent ?? "");

describe("RenderedDiff word marks", () => {
  it("washes the changed words of a changed block on each side", () => {
    renderDiff("The quick brown fox jumps over it.\n", "The quick red fox jumps over it.\n");
    expect(wordsIn(sideOf("before"))).toEqual(["brown"]);
    expect(wordsIn(sideOf("after"))).toEqual(["red"]);
    expect(sideOf("before").closest("[data-diff-block]")?.getAttribute("data-diff-block")).toBe(
      "changed",
    );
    // The washed words stay inside the ins/del, and the text read is unchanged.
    expect(sideOf("before").querySelector(".md")?.textContent).toBe(
      "The quick brown fox jumps over it.",
    );
    expect(sideOf("after").querySelector(".md")?.textContent).toBe(
      "The quick red fox jumps over it.",
    );
    expect(sideOf("after").querySelector("ins, del")).toBeNull();
  });

  it("gives added and removed blocks no word marks", () => {
    renderDiff("Stays put.\n\nGoes away.\n", "Stays put.\n");
    expect(document.querySelector('[data-diff-block="removed"]')).not.toBeNull();
    expect(document.querySelectorAll(".diff-word")).toHaveLength(0);
    cleanup();
    renderDiff("Stays put.\n", "Stays put.\n\nArrives now.\n");
    expect(document.querySelector('[data-diff-block="added"]')).not.toBeNull();
    expect(document.querySelectorAll(".diff-word")).toHaveLength(0);
  });

  it("gives an unrelated pair only the side wash", () => {
    renderDiff("alpha beta gamma delta\n", "one two three four\n");
    expect(document.querySelector('[data-diff-block="changed"]')).not.toBeNull();
    expect(document.querySelectorAll(".diff-word")).toHaveLength(0);
  });

  it("marks words in a block that resolves a link through a definition", () => {
    const before = "See the [old guide][g] for more detail.\n\n[g]: https://example.com\n";
    const after = "See the [new guide][g] for more detail.\n\n[g]: https://example.com\n";
    renderDiff(before, after);
    expect(wordsIn(sideOf("before"))).toEqual(["old"]);
    expect(wordsIn(sideOf("after"))).toEqual(["new"]);
    expect(sideOf("after").querySelector("a")?.textContent).toBe("new guide");
  });
});
