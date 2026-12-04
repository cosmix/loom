import type { ChecklistView, OfferView } from "@/plan/api/schema";

function isExecutionOffer(offer: OfferView | null): boolean {
  return offer?.kind === "start_run" || offer?.kind === "pressure_test";
}

/** Removes the execution actions from a hosted checklist while keeping its items and plan facts. */
export function hideExecutionOffers(checklist: ChecklistView): ChecklistView {
  return {
    ...checklist,
    primary: isExecutionOffer(checklist.primary) ? null : checklist.primary,
    secondary: checklist.secondary.filter((offer) => !isExecutionOffer(offer)),
    items: checklist.items.map((item) =>
      isExecutionOffer(item.offer) ? { ...item, offer: null } : item,
    ),
  };
}

/** Every offer the checklist carries, in the order the pages look for one: primary, secondary, items. */
export function allOffers(checklist: ChecklistView): OfferView[] {
  return [
    checklist.primary,
    ...checklist.secondary,
    ...checklist.items.map((item) => item.offer),
  ].filter((offer) => offer !== null);
}
