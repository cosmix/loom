import { useEffect, useRef, useState, type MouseEvent } from "react";
import { useInRouterContext, useNavigate } from "react-router";

import { Button } from "@/components/ui/button";
import type { InboxItemView } from "@/plan/api/schema-inbox";
import { PopoverContent } from "@/plan/header/popover";
import { ActionError } from "@/plan/ui/action-error";

import { InboxEmpty, InboxLede, InboxNoMatch } from "./inbox-empty";
import { InboxFilters, initialFilters, matches } from "./inbox-filters";
import { InboxItem } from "./inbox-item";
import { itemHref } from "./item-href";
import { useInboxList, useInboxRead } from "./use-inbox-list";

type Props = {
  onNavigate: (focusPlace: boolean) => void;
  /** Gap under the trigger; a trigger inside another popover passes one that clears its box. */
  sideOffset?: number;
};
type ContentProps = Props & { navigate: (href: string) => void };

function useOpenItem(
  { onNavigate, navigate }: ContentProps,
  mark: ReturnType<typeof useInboxRead>["mark"],
) {
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  return (event: MouseEvent<HTMLAnchorElement>, item: InboxItemView) => {
    if (event.defaultPrevented) return;
    const modified =
      event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey;
    const read = { keys: [item.key], read: true };
    if (modified) {
      if (item.unread) void mark(read);
      return;
    }
    event.preventDefault();
    const follow = () => {
      if (!mounted.current) return;
      onNavigate(item.place.kind !== "feature");
      navigate(itemHref(item));
    };
    if (item.unread) void mark(read, follow);
    else follow();
  };
}

function oldestFirst(a: InboxItemView, b: InboxItemView) {
  return Date.parse(a.at) - Date.parse(b.at);
}

type RowsProps = Pick<Parameters<typeof InboxItem>[0], "busy" | "onOpen" | "onMarkUnread">;

function ItemGroups({ items, ...props }: RowsProps & { items: InboxItemView[] }) {
  const waiting = items.filter((item) => item.waiting?.kind === "waiting").sort(oldestFirst);
  const rest = items
    .filter((item) => item.waiting?.kind !== "waiting")
    .sort((a, b) => oldestFirst(b, a));
  const rows = (items: InboxItemView[]) =>
    items.map((item) => <InboxItem key={item.key} item={item} {...props} />);
  return (
    <>
      {waiting.length > 0 && (
        <section>
          <h3 className="px-2 pt-1 font-semibold">Waiting on you</h3>
          <ul aria-label="Waiting on you" className="divide-y divide-border">
            {rows(waiting)}
          </ul>
        </section>
      )}
      {rest.length > 0 && (
        <ul aria-label="Inbox items" className="divide-y divide-border">
          {rows(rest)}
        </ul>
      )}
    </>
  );
}

function InboxActions({
  busy,
  hasUnread,
  markAll,
}: {
  busy: boolean;
  hasUnread: boolean;
  markAll: () => void;
}) {
  const disabled = busy || !hasUnread;
  return (
    <div className="flex items-center justify-between gap-2">
      <h2 className="font-semibold">Inbox</h2>
      <Button
        type="button"
        variant="ghost"
        size="sm"
        className="plan-button aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
        aria-disabled={disabled}
        onClick={() => {
          if (!disabled) markAll();
        }}
      >
        Mark all read
      </Button>
    </div>
  );
}

function InboxProblem({
  message,
  retry,
  busy,
  mutation,
}: {
  message: string;
  retry: () => void;
  busy: boolean;
  mutation: boolean;
}) {
  return (
    <div>
      <ActionError
        title={mutation ? "Could not update Inbox" : "Could not load Inbox"}
        message={message}
      />
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="plan-button"
        disabled={busy}
        onClick={retry}
      >
        Retry
      </Button>
    </div>
  );
}

function InboxContent(props: ContentProps) {
  const { items, error, retry, revision } = useInboxList();
  const { busy, failure, mark } = useInboxRead(items, revision);
  const [filters, setFilters] = useState(initialFilters);
  const closingForPlace = useRef(false);
  const firstFilter = useRef<HTMLSelectElement>(null);
  const onOpen = useOpenItem(
    {
      ...props,
      onNavigate: (focusPlace) => {
        closingForPlace.current = focusPlace;
        props.onNavigate(focusPlace);
      },
    },
    mark,
  );
  const matching = (items ?? []).filter((item) => matches(item, filters));
  const problem = failure ?? (error === undefined ? undefined : { message: error, retry });
  return (
    <PopoverContent
      data-loom-plan
      aria-label="Inbox"
      align="end"
      // A phone's popover keeps a gap to both viewport edges; without it Radix shifts the box flush.
      collisionPadding={16}
      sideOffset={props.sideOffset}
      onCloseAutoFocus={(event) => {
        if (closingForPlace.current) event.preventDefault();
      }}
      className="w-[min(28rem,calc(100vw-2rem))] max-h-(--radix-popover-content-available-height) gap-2"
    >
      <InboxActions
        busy={busy}
        hasUnread={items?.some((item) => item.unread) ?? false}
        markAll={() => void mark(null)}
      />
      <InboxLede />
      {items?.length ? (
        <InboxFilters items={items} first={firstFilter} {...{ filters, setFilters }} />
      ) : null}
      {/* The popover is only as tall as its content, up to the space the viewport leaves it.
          Past that cap only this region scrolls, so the heading and filters stay in view. */}
      <div data-slot="inbox-scroll" className="flex min-h-0 flex-col gap-2 overflow-y-auto">
        {problem && <InboxProblem {...problem} busy={busy} mutation={failure !== undefined} />}
        {!items && !problem && <p role="status">Loading inbox…</p>}
        {items?.length === 0 && <InboxEmpty />}
        {items?.length && matching.length === 0 ? (
          <InboxNoMatch
            clear={() => {
              setFilters(initialFilters);
              // The button unmounts with the empty result; this popover is not modal, so focus
              // would fall to the page.
              firstFilter.current?.focus();
            }}
          />
        ) : null}
        <ItemGroups
          items={matching}
          busy={busy}
          onOpen={onOpen}
          onMarkUnread={(key) => void mark({ keys: [key], read: false })}
        />
      </div>
    </PopoverContent>
  );
}

function RoutedInboxContent(props: Props) {
  const navigate = useNavigate();
  return <InboxContent {...props} navigate={navigate} />;
}

export function InboxPopover(props: Props) {
  return useInRouterContext() ? (
    <RoutedInboxContent {...props} />
  ) : (
    <InboxContent {...props} navigate={(href) => window.location.assign(href)} />
  );
}
