import type { DocView } from "@/plan/api/schema-files";

import { splitPlan } from "./split";

/** UTF-16 offset where the separately rendered plan record begins. */
export function planSourceTail(doc: DocView | undefined): number | undefined {
  if (!doc?.plan) return undefined;
  const { record } = splitPlan(doc.text, doc.plan.metadata_line);
  return record ? doc.text.length - record.length : undefined;
}

export function planRecordOffset(block: HTMLElement): number {
  const record = block.closest("[data-doc-container] > article > .md:not(:first-child)");
  return Number(record?.closest<HTMLElement>("[data-doc-container]")?.dataset.srcTail ?? 0);
}
