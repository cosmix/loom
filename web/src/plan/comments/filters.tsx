import type { ThreadView } from "@/plan/api/schema-comments";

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
    <fieldset className="flex flex-wrap items-center gap-x-3 gap-y-2 text-sm">
      <legend className="sr-only">Filter comments</legend>
      <label className="flex items-center gap-1">
        Status
        <select
          className="rounded border border-hairline bg-background px-1 py-0.5"
          value={filters.state}
          onChange={(event) => {
            const state = event.currentTarget.value;
            if (state === "open" || state === "resolved" || state === "all") {
              onChange({ ...filters, state });
            }
          }}
        >
          <option value="open">Open</option>
          <option value="resolved">Resolved</option>
          <option value="all">All</option>
        </select>
      </label>
      {signedIn && (
        <>
          <label className="flex items-center gap-1">
            <input
              type="checkbox"
              checked={filters.mentionsMe}
              onChange={(event) =>
                onChange({ ...filters, mentionsMe: event.currentTarget.checked })
              }
            />
            Mentions me
          </label>
          <label className="flex items-center gap-1">
            <input
              type="checkbox"
              checked={filters.mine}
              onChange={(event) => onChange({ ...filters, mine: event.currentTarget.checked })}
            />
            Mine
          </label>
        </>
      )}
    </fieldset>
  );
}
