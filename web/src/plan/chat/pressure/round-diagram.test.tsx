import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { RoundDiagram } from "./round-diagram";

afterEach(cleanup);

function mount(rounds = 1, codexSkipped = false, agySkipped = false) {
  return render(
    <RoundDiagram
      rounds={rounds}
      codexSkipped={codexSkipped}
      agySkipped={agySkipped}
      review={<span>Review picker</span>}
      secondReview={<span>Second review picker</span>}
      agyReview={<span>Agy review picker</span>}
      address={<span>Address picker</span>}
    />,
  );
}

it.each([
  [1, "Each round, once"],
  [2, "Each round, 2 times"],
  [3, "Each round, 3 times"],
] as const)("labels the frame for %i rounds", (rounds, legend) => {
  mount(rounds);

  expect(screen.getByText(legend)).toBeTruthy();
});

it("exposes one named frame group containing all four nodes", () => {
  mount();

  const frame = within(screen.getByRole("group", { name: "One pressure-test round" }));
  expect(frame.getByRole("region", { name: "Review" })).toBeTruthy();
  expect(frame.getByRole("region", { name: "Second review" })).toBeTruthy();
  expect(frame.getByRole("region", { name: "Agy review" })).toBeTruthy();
  expect(frame.getByRole("region", { name: "Address" })).toBeTruthy();
});

it.each([
  ["Review", "/pressure", "pressure"],
  ["Second review", "$pressure", "codex"],
  ["Agy review", "read-only", "agy"],
  ["Address", "/address", "drafting"],
] as const)("renders the %s title, command chip and paused glyph", (title, command, kind) => {
  mount();

  const node = screen.getByRole("region", { name: title });
  expect(within(node).getByText(title)).toBeTruthy();
  expect(within(node).getByText(command).tagName).toBe("CODE");
  const glyph = node.querySelector(`[data-kind="${kind}"]`);
  expect(glyph?.getAttribute("data-paused")).toBe("true");
  expect(glyph?.getAttribute("aria-hidden")).toBe("true");
});

it("names the agent behind each node and the Claude team size", () => {
  mount();

  const review = within(screen.getByRole("region", { name: "Review" }));
  expect(review.getByText("/pressure").closest("p")?.textContent).toBe(
    "Claude /pressure · a team of 3",
  );
  const second = within(screen.getByRole("region", { name: "Second review" }));
  expect(second.getByText("$pressure").closest("p")?.textContent).toBe("Codex $pressure");
  const agy = within(screen.getByRole("region", { name: "Agy review" }));
  expect(agy.getByText("read-only").closest("p")?.textContent).toBe("Agy read-only");
  const address = within(screen.getByRole("region", { name: "Address" }));
  expect(address.getByText("/address").closest("p")?.textContent).toBe("Claude /address");
});

it("places the reviews in column 1 and Address across all three rows of column 3", () => {
  mount();

  const cell = (name: string) => screen.getByRole("region", { name }).parentElement as HTMLElement;
  expect(cell("Review").className).toContain("col-start-1 row-start-1");
  expect(cell("Second review").className).toContain("col-start-1 row-start-2");
  expect(cell("Agy review").className).toContain("col-start-1 row-start-3");
  expect(cell("Address").className).toContain("col-start-3 row-span-3");
  expect(cell("Address").parentElement?.className).toContain(
    "grid-cols-[minmax(0,1fr)_46px_minmax(0,1fr)]",
  );
});

it("marks only the second reviews as background", () => {
  mount();

  const secondReview = screen.getByRole("region", { name: "Second review" });
  expect(within(secondReview).getByText("background")).toBeTruthy();
  expect(screen.getAllByText("background")).toHaveLength(2);
});

it.each([
  ["Review", "Review picker"],
  ["Second review", "Second review picker"],
  ["Agy review", "Agy review picker"],
  ["Address", "Address picker"],
] as const)("renders the slot inside %s", (title, slot) => {
  mount();

  const node = screen.getByRole("region", { name: title });
  expect(within(node).getByText(slot)).toBe(screen.getByText(slot));
});

it("draws a Claude-only round's second review and address as steps that will not run", () => {
  mount(1, true, true);

  expect(screen.getByText("Review picker")).toBeTruthy();
  for (const name of ["Second review", "Agy review", "Address"]) {
    const node = within(screen.getByRole("region", { name }));
    expect(node.getByText("will not run")).toBeTruthy();
  }
  expect(screen.queryByText("Second review picker")).toBeNull();
  expect(screen.queryByText("Address picker")).toBeNull();
  expect(screen.queryByText("background")).toBeNull();
});

it("draws only the missing reviewer as a step that will not run and keeps Address", () => {
  mount(1, false, true);

  const agy = within(screen.getByRole("region", { name: "Agy review" }));
  expect(agy.getByText("will not run")).toBeTruthy();
  expect(screen.queryByText("Agy review picker")).toBeNull();
  expect(screen.getByText("Second review picker")).toBeTruthy();
  expect(screen.getByText("Address picker")).toBeTruthy();
  expect(screen.queryAllByText("will not run")).toHaveLength(1);
});
