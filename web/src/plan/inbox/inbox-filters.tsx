import type { Ref } from "react";

import type { InboxItemView } from "@/plan/api/schema-inbox";
import { visibleControls } from "@/plan/chat/visible-controls";

const groups: Record<string, readonly InboxItemView["kind"][]> = {
  Mentions: ["mention"],
  Replies: ["reply"],
  Reviews: ["review_request", "review_answer", "unrequested_answer"],
  "Roles and levels": ["role_change", "level_change"],
  Prompts: ["prompt"],
};

export const initialFilters = { unread: false, feature: "", kind: "" };
type Filters = typeof initialFilters;

export function matches(item: InboxItemView, { unread, feature, kind }: Filters): boolean {
  return (
    (!unread || item.unread) &&
    (!feature || (item.feature === feature && item.kind !== "level_change")) &&
    (!kind || Boolean(groups[kind]?.includes(item.kind)))
  );
}

export function InboxFilters({
  items,
  filters,
  setFilters,
  first,
}: {
  items: InboxItemView[];
  filters: Filters;
  setFilters: (next: Filters) => void;
  /** The first control, where focus goes when "Clear filters" removes the button it was on. */
  first?: Ref<HTMLSelectElement>;
}) {
  const features = new Map(
    items.flatMap(({ feature, feature_name }) =>
      feature ? [[feature, feature_name ?? feature] as const] : [],
    ),
  );
  const ordered = [...features].sort((a, b) => a[1].localeCompare(b[1]));
  const style =
    "min-w-0 rounded-md border border-border bg-popover px-1 py-1 text-popover-foreground";
  return (
    <div className="flex flex-wrap gap-2">
      <select
        ref={first}
        aria-label="Read status"
        className={style}
        value={filters.unread ? "unread" : "all"}
        onChange={(event) => setFilters({ ...filters, unread: event.target.value === "unread" })}
      >
        <option value="all">All</option>
        <option value="unread">Unread</option>
      </select>
      <select
        aria-label="Feature"
        className={style}
        value={filters.feature}
        onChange={(event) => setFilters({ ...filters, feature: event.target.value })}
      >
        <option value="">All features</option>
        {filters.feature && !features.has(filters.feature) && (
          <option value={filters.feature}>{visibleControls(filters.feature)}</option>
        )}
        {ordered.map(([id, name]) => (
          <option key={id} value={id}>
            {visibleControls(name)}
          </option>
        ))}
      </select>
      <select
        aria-label="Kind"
        className={style}
        value={filters.kind}
        onChange={(event) => setFilters({ ...filters, kind: event.target.value })}
      >
        <option value="">All kinds</option>
        {Object.keys(groups).map((group) => (
          <option key={group}>{group}</option>
        ))}
      </select>
    </div>
  );
}
