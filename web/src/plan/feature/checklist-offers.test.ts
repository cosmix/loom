import { expect, it } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import { checklistViewSchema, type OfferView } from "@/plan/api/schema";

import { allOffers, hideExecutionOffers } from "./checklist-offers";

const start: OfferView = { id: "run", kind: "start_run", label: "Start a run", target: null };
const pressure: OfferView = {
  id: "test",
  kind: "pressure_test",
  label: "Pressure-test",
  target: "doc/plans/PLAN-one.md",
};
const write: OfferView = { id: "write", kind: "write_plan", label: "Write plan", target: null };

it.each([start, pressure])(
  "removes execution offers from every checklist slot ($kind)",
  (primary) => {
    const checklist = checklistViewSchema.parse({
      ...checklistFixture.checklists[0]!,
      primary,
      secondary: [pressure, write, start],
      items: [
        { step: 5, text: "Test", path: pressure.target, offer: pressure },
        { step: 6, text: "Run", path: null, offer: start },
        { step: 4, text: "Write", path: null, offer: write },
      ],
    });
    const filtered = hideExecutionOffers(checklist);

    expect(filtered).toEqual({
      ...checklist,
      primary: null,
      secondary: [write],
      items: [
        { ...checklist.items[0], offer: null },
        { ...checklist.items[1], offer: null },
        checklist.items[2],
      ],
    });
    expect(allOffers(checklist)).toEqual([primary, pressure, write, start, pressure, start, write]);
    expect(hideExecutionOffers({ ...checklist, primary: write }).primary).toBe(write);
  },
);
