import { ChevronRightIcon, SearchIcon } from "lucide-react";
import type { KeyboardEvent, ReactNode, RefObject } from "react";

import { DialogTitle } from "@/components/ui/dialog";
import { Kbd } from "@/components/ui/kbd";
import type { HelpSearch } from "@/plan/help/help-search";
import type { PlannerHelpTopic } from "@/plan/help/topics";

const STEP: Record<string, 1 | -1> = { ArrowDown: 1, ArrowUp: -1 };

/** The row a key moves to from `index` among `count` rows, wrapping; null for any other key. */
function targetRow(key: string, index: number, count: number): number | null {
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  const step = STEP[key];
  return step === undefined ? null : (index + step + count) % count;
}

/** Moves focus among the rows of the list the key was pressed in; the index landed on, or null. */
function moveFocus(event: KeyboardEvent<HTMLElement>): number | null {
  if (event.altKey || event.ctrlKey || event.metaKey) return null;
  const rows = Array.from(event.currentTarget.querySelectorAll<HTMLElement>(".planner-help-topic"));
  const from = rows.indexOf(document.activeElement as HTMLElement);
  const to = from < 0 ? null : targetRow(event.key, from, rows.length);
  if (to === null) return null;
  event.preventDefault();
  rows[to]!.focus();
  return to;
}

/** The one topic row in the Tab order: the current topic's, or the first when it is filtered out. */
export function focusTabStop(within: HTMLElement | null): boolean {
  const row = within?.querySelector<HTMLElement>('.planner-help-topic[tabindex="0"]');
  row?.focus();
  return row != null;
}

interface TopicNavigationProps {
  rail: RefObject<HTMLElement | null>;
  search: HelpSearch;
  topics: readonly PlannerHelpTopic[];
  /** The topic whose row is in the Tab order. */
  stop: string | undefined;
  /** The topic drawn in the pane beside the rail; none while the list stands alone. */
  current: string | undefined;
  /** The list stands alone (a narrow dialog): rows carry their description and open the topic. */
  alone: boolean;
  onOpen: (topic: PlannerHelpTopic) => void;
  /** Called as an arrow key moves through the rows, so the pane follows the focused row. */
  onMove?: (topic: PlannerHelpTopic) => void;
  /** Drawn in place of the rows when the search matches nothing and the list stands alone. */
  empty?: ReactNode;
}

/**
 * The rail: the dialog's title, the search and one row per topic. The rows are one Tab stop;
 * Up, Down, Home and End move through them, wrapping.
 */
export function TopicNavigation({
  rail,
  search,
  topics,
  stop,
  current,
  alone,
  onOpen,
  onMove,
  empty,
}: TopicNavigationProps) {
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const to = moveFocus(event);
    if (to !== null) onMove?.(topics[to]!);
  };
  return (
    <aside ref={rail} className="planner-help-rail">
      <header className="planner-help-rail-head">
        <DialogTitle>Help</DialogTitle>
        <TopicSearch
          search={search}
          onLeave={() => focusTabStop(rail.current)}
          onSubmit={() => topics[0] && onOpen(topics[0])}
        />
      </header>
      <nav className="planner-help-nav" aria-label="Help topics" onKeyDown={onKeyDown}>
        {topics.map((topic) => (
          <TopicRow
            key={topic.id}
            topic={topic}
            current={topic.id === current}
            tabStop={topic.id === stop}
            alone={alone}
            onOpen={onOpen}
          />
        ))}
      </nav>
      {topics.length === 0 && empty}
      <KeyHints />
    </aside>
  );
}

function KeyHints() {
  return (
    <p className="planner-help-keys">
      <span>
        <Kbd>?</Kbd> opens this guide
      </span>
      <span>
        <Kbd>Esc</Kbd> closes
      </span>
    </p>
  );
}

function TopicSearch({
  search,
  onLeave,
  onSubmit,
}: {
  search: HelpSearch;
  /** Down leaves the field for the rows. */
  onLeave: () => void;
  /** Enter opens the first match. */
  onSubmit: () => void;
}) {
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      onLeave();
    } else if (event.key === "Enter") {
      event.preventDefault();
      onSubmit();
    }
  };
  return (
    <label className="planner-help-search">
      <SearchIcon aria-hidden="true" />
      <span className="sr-only">Search help</span>
      <input
        ref={search.input}
        type="search"
        aria-label="Search help"
        placeholder="Search help"
        value={search.query}
        onChange={(event) => search.setQuery(event.target.value)}
        onKeyDown={onKeyDown}
      />
      <Kbd>/</Kbd>
    </label>
  );
}

function TopicRow({
  topic,
  current,
  tabStop,
  alone,
  onOpen,
}: {
  topic: PlannerHelpTopic;
  current: boolean;
  tabStop: boolean;
  alone: boolean;
  onOpen: (topic: PlannerHelpTopic) => void;
}) {
  return (
    <button
      type="button"
      className="planner-help-topic"
      data-alone={alone || undefined}
      aria-current={current ? "page" : undefined}
      tabIndex={tabStop ? 0 : -1}
      // Beside the pane a row is its label alone; its description is the hover text.
      title={alone ? undefined : topic.description}
      onClick={() => onOpen(topic)}
    >
      <topic.Icon aria-hidden="true" />
      <span className="planner-help-topic-copy">
        <span className="planner-help-topic-label">{topic.label}</span>
        {alone && <span className="planner-help-topic-about">{topic.description}</span>}
      </span>
      {alone && <ChevronRightIcon className="planner-help-topic-chevron" aria-hidden="true" />}
    </button>
  );
}
