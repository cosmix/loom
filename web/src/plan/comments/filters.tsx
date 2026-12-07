import { AtSign, UserRound, type LucideIcon } from "lucide-react";

import type { ThreadView } from "@/plan/api/schema-comments";
import { SegmentedToggle } from "@/plan/ui/segmented-toggle";

type ThreadStateFilter = ThreadView["state"] | "all";

export type ThreadFilters = {
  state: ThreadStateFilter;
  mentionsMe: boolean;
  mine: boolean;
};

export const initialThreadFilters: ThreadFilters = {
  state: "open",
  mentionsMe: false,
  mine: false,
};

const STATES = [
  { value: "open", label: "Open" },
  { value: "resolved", label: "Resolved" },
  { value: "all", label: "All" },
] as const;

export function filterThreads(
  threads: ThreadView[],
  { state, mentionsMe, mine }: ThreadFilters,
  person: string | undefined,
) {
  return threads.filter((thread) => {
    if (state !== "all" && thread.state !== state) return false;
    if (mine && thread.created_by.id !== person) return false;
    return (
      !mentionsMe ||
      thread.comments.some(
        (comment) => !comment.deleted && person !== undefined && comment.mentions.includes(person),
      )
    );
  });
}

/** A checkbox drawn as a quiet chip: its glyph and word, filled while it is on. */
function FilterChip({
  icon: Icon,
  label,
  checked,
  onChange,
}: {
  icon: LucideIcon;
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="comments-chip">
      <input
        type="checkbox"
        className="sr-only"
        checked={checked}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <Icon aria-hidden="true" />
      {label}
    </label>
  );
}

export function CommentFilters({
  filters,
  onChange,
  signedIn,
}: {
  filters: ThreadFilters;
  onChange: (filters: ThreadFilters) => void;
  signedIn: boolean;
}) {
  return (
    <div className="comments-filters">
      <SegmentedToggle
        label="Status"
        options={STATES}
        value={filters.state}
        onChange={(state) => onChange({ ...filters, state })}
      />
      {signedIn && (
        <fieldset className="comments-filters__people">
          <legend className="sr-only">Show only</legend>
          <FilterChip
            icon={AtSign}
            label="Mentions me"
            checked={filters.mentionsMe}
            onChange={(mentionsMe) => onChange({ ...filters, mentionsMe })}
          />
          <FilterChip
            icon={UserRound}
            label="Mine"
            checked={filters.mine}
            onChange={(mine) => onChange({ ...filters, mine })}
          />
        </fieldset>
      )}
    </div>
  );
}
