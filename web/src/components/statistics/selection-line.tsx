import type { ReactNode } from "react";

import { dayOf } from "@/lib/statistics/days";
import { hourRuns, spanText, weekdayRuns } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

interface LineProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
  /// Moves focus and scroll back to the panel that holds the controls.
  onChangeSelection: () => void;
}

/// Projects named in full before the rest fold into "+N more".
const NAMED_PROJECTS = 3;

/// The dates, weekdays, hours, projects and lane back to what a fresh page shows.
/// The measure and the comparison are choices about how to read the figures and stay.
export function resetSelection(params: StatsParams): StatsParams {
  const { range, from, to, bucket, weekdays, hours, projects, lane } = DEFAULT_PARAMS;
  return { ...params, range, from, to, bucket, weekdays, hours, projects, lane };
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
      {hidden.length > 0 ? <span title={hidden.join(", ")}>+{hidden.length} more</span> : null}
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

function ProjectsTag({ view, set }: TagsProps) {
  const names = view.projects.filter((project) => project.selected).map(({ name }) => name);
  const changed = names.length > 0 && names.length < view.projects.length;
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

/// Shown only while one lane is chosen: the default needs no tag, and the filter would
/// otherwise change the figures with nothing on the line to say so.
function LaneTag({ params, set }: TagsProps) {
  if (params.lane === "all") return null;
  const text = params.lane === "claude" ? "Claude only" : "Codex only";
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

function Filters({ view, params, onParams }: Omit<LineProps, "onChangeSelection">) {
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

/// The compared period as the toggle for the comparison, or the reason there is none.
function CompareToggle({ view, params, onParams }: Omit<LineProps, "onChangeSelection">) {
  const { state, before } = view.comparison;
  const toggle = () => onParams({ ...params, compare: !params.compare });
  if (state === "all") {
    // "All" starts at the first activity, so no period lies before it.
    return (
      <button type="button" className="st-btn st-btn-small" aria-pressed={false} disabled>
        No period before All
      </button>
    );
  }
  if (state === "off") {
    return (
      <button type="button" className="st-btn st-btn-small" aria-pressed={false} onClick={toggle}>
        Compare with the period before
      </button>
    );
  }
  const span = before ? spanText(before) : "the period before";
  return (
    <>
      <span className="st-sub">compared with</span>
      <button
        type="button"
        className="st-btn st-btn-small"
        aria-pressed
        aria-label={`Compared with ${span}`}
        title="Turn the comparison off"
        onClick={toggle}
      >
        {span}
      </button>
    </>
  );
}

/// The selection read back in one line. It is the only part of the panel that stays at the
/// top of the page while the page scrolls.
export function SelectionLine(props: LineProps) {
  const { params, onParams, onChangeSelection } = props;
  return (
    <section className="st-line" aria-label="Current selection">
      <div className="st-line-bar">
        <div className="st-line-tags">
          <span className="st-sub">Showing</span>
          <Filters {...props} />
          <CompareToggle {...props} />
        </div>
        <div className="st-line-end">
          <button
            type="button"
            className="st-btn st-btn-small st-line-change"
            onClick={onChangeSelection}
          >
            Change selection
          </button>
          <button
            type="button"
            className="st-btn st-btn-small st-btn-quiet"
            onClick={() => onParams(resetSelection(params))}
          >
            Reset selection
          </button>
        </div>
      </div>
    </section>
  );
}
