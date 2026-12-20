import { type ReactNode, useEffect, useRef } from "react";

import type { Lane as ModelLane } from "@/api/schema";
import {
  dateSpan,
  datesOf,
  DayBars,
  type SelectionProps,
} from "@/components/statistics/date-strip";
import { dayOf } from "@/lib/statistics/days";
import { hourRuns, spanText, weekdayRuns } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

interface LineProps extends SelectionProps {
  /// Moves focus and scroll back to the panel that holds the controls.
  onChangeSelection: () => void;
  /// The panel has scrolled out of view above: the strip shows. At rest it is hidden, so it
  /// does not repeat what the panel beside it says.
  shown: boolean;
  /// Called when the strip hides while focus is inside it: moves the focus to the panel's first
  /// control, so it never rests on a control that is gone.
  onHide: () => void;
}

/// Projects named before the rest fold into "+N more": the strip is one line where it can be.
const NAMED_PROJECTS = 2;

/// Plot height of the miniature of the daily strip, in pixels.
const MINI_HEIGHT = 26;

/// The panel's daily strip in small, with the band on the dates. It draws what the dates tag
/// beside it says, so assistive technology skips it.
function MiniDates(props: SelectionProps) {
  const dates = datesOf(props);
  const { days, max } = props.view.calendar;
  return (
    <div className="st-line-mini" aria-hidden="true">
      <DayBars
        dates={dates}
        values={days.map((day) => day.value)}
        max={max}
        name="Activity per day"
        height={MINI_HEIGHT}
      />
      <span className="st-line-band" style={dateSpan(dates)} />
    </div>
  );
}

interface TagProps {
  filter: string;
  /// Set when the filter differs from its default; the tag is tinted and can be removed.
  remove?: { label: string; onRemove: () => void };
  children: ReactNode;
}

function Tag({ filter, remove, children }: TagProps) {
  return (
    <span className="st-tag" data-filter={filter} data-changed={remove ? "true" : undefined}>
      {children}
      {remove ? (
        <button
          type="button"
          className="st-tag-remove"
          aria-label={`Remove filter: ${remove.label}`}
          onClick={remove.onRemove}
        >
          <span aria-hidden="true">×</span>
        </button>
      ) : null}
    </span>
  );
}

function ProjectNames({ names }: { names: readonly string[] }) {
  const shown = names.slice(0, NAMED_PROJECTS);
  const hidden = names.slice(NAMED_PROJECTS);
  return (
    <>
      {shown.map((name, index) => (
        <span key={name}>
          <span className="st-tag-name" title={name}>
            {name}
          </span>
          {index < shown.length - 1 || hidden.length > 0 ? "," : ""}
        </span>
      ))}
      {hidden.length > 0 ? (
        <span title={hidden.join(", ")}>
          +{hidden.length} more<span className="sr-only">: {hidden.join(", ")}</span>
        </span>
      ) : null}
    </>
  );
}

interface TagsProps {
  view: StatsView;
  params: StatsParams;
  set: (next: Partial<StatsParams>) => void;
}

function DatesTag({ view, params, set }: TagsProps) {
  const span = spanText({ from: dayOf(view.window.from), to: dayOf(view.window.to) });
  const { range, from, to, bucket } = DEFAULT_PARAMS;
  const changed = params.from !== null || params.range !== range;
  return (
    <Tag
      filter="dates"
      remove={
        changed ? { label: span, onRemove: () => set({ range, from, to, bucket }) } : undefined
      }
    >
      {span}
    </Tag>
  );
}

function WeekdayTag({ view, set }: TagsProps) {
  const flags = view.selection.weekdays;
  const text = flags.every(Boolean) ? null : weekdayRuns(flags);
  return (
    <Tag
      filter="weekdays"
      remove={text ? { label: text, onRemove: () => set({ weekdays: [] }) } : undefined}
    >
      {text ?? "all week"}
    </Tag>
  );
}

function HourTag({ view, set }: TagsProps) {
  const flags = view.selection.hours;
  const text = flags.every(Boolean) ? null : hourRuns(flags);
  return (
    <Tag
      filter="hours"
      remove={text ? { label: text, onRemove: () => set({ hours: [] }) } : undefined}
    >
      {text ?? "all day"}
    </Tag>
  );
}

/// Read from the parameters, not the window's projects: a chosen project with nothing in the
/// window is still a filter, and the page is empty because of it.
function ProjectsTag({ params, set }: TagsProps) {
  const names = params.projects;
  const changed = names.length > 0;
  return (
    <Tag
      filter="projects"
      remove={
        changed ? { label: names.join(", "), onRemove: () => set({ projects: [] }) } : undefined
      }
    >
      {changed ? <ProjectNames names={names} /> : "all projects"}
    </Tag>
  );
}

const LANE_ONLY: Record<ModelLane, string> = {
  claude: "Claude only",
  codex: "Codex only",
  agy: "Agy only",
};

/// Shown only while one lane is chosen: the default needs no tag, and the filter would
/// otherwise change the figures with nothing on the line to say so.
function LaneTag({ params, set }: TagsProps) {
  if (params.lane === "all") return null;
  const text = LANE_ONLY[params.lane];
  return (
    <Tag filter="lane" remove={{ label: text, onRemove: () => set({ lane: DEFAULT_PARAMS.lane }) }}>
      {text}
    </Tag>
  );
}

function MeasureTag({ view, params, set }: TagsProps) {
  const text = view.unitLabel.toLowerCase();
  const changed = params.unit !== DEFAULT_PARAMS.unit;
  return (
    <Tag
      filter="measure"
      remove={
        changed ? { label: text, onRemove: () => set({ unit: DEFAULT_PARAMS.unit }) } : undefined
      }
    >
      {text}
    </Tag>
  );
}

function Filters({ view, params, onParams }: SelectionProps) {
  const tags = {
    view,
    params,
    set: (next: Partial<StatsParams>) => onParams({ ...params, ...next }),
  };
  return (
    <>
      <DatesTag {...tags} />
      <WeekdayTag {...tags} />
      <HourTag {...tags} />
      <ProjectsTag {...tags} />
      <LaneTag {...tags} />
      <MeasureTag {...tags} />
    </>
  );
}

/// The selection in one thin strip, in view once the panel has scrolled away: the daily strip
/// in small, the selection as tags, and the way back to the panel.
export function SelectionLine({ onChangeSelection, onHide, shown, ...selection }: LineProps) {
  const line = useRef<HTMLElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!shown && line.current?.contains(document.activeElement)) onHide();
  }, [shown, onHide]);
  // A removed filter takes its button with it: the focus goes to the strip's lasting control.
  const remove = (next: StatsParams) => {
    selection.onParams(next);
    back.current?.focus();
  };
  return (
    <section
      className="st-line"
      ref={line}
      aria-label="Current selection"
      data-shown={shown || undefined}
    >
      <div className="st-line-bar">
        <MiniDates {...selection} />
        <div className="st-line-tags">
          <Filters {...selection} onParams={remove} />
        </div>
        <button
          type="button"
          className="st-btn st-btn-small"
          ref={back}
          onClick={onChangeSelection}
        >
          Change selection
        </button>
      </div>
    </section>
  );
}
