import { useId, type ReactNode } from "react";

import { dayOf } from "@/lib/statistics/days";
import { hourName, plural, runsText, spanText, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import {
  bucketFor,
  toggleIndex,
  type Lane,
  type Range,
  type StatsParams,
  type Unit,
} from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

interface Props {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

const RANGES: readonly { value: Range; label: string }[] = [
  { value: 7, label: "7 days" },
  { value: 30, label: "30 days" },
  { value: 90, label: "90 days" },
  { value: 365, label: "1 year" },
  { value: "all", label: "All" },
];

const UNITS: readonly { value: Unit; label: string }[] = [
  { value: "tokens", label: "Tokens" },
  { value: "weighted", label: "Weighted" },
  { value: "cost", label: "Cost" },
];

const LANES: readonly { value: Lane; label: string }[] = [
  { value: "all", label: "All" },
  { value: "claude", label: "Claude" },
  { value: "codex", label: "Codex" },
];

const WORKDAYS = [0, 1, 2, 3, 4];

/// `from` up to but not including `to`.
function hourRun(from: number, to: number): number[] {
  return Array.from({ length: to - from }, (_, i) => from + i);
}

const HOUR_PRESETS: readonly { label: string; hours: number[] }[] = [
  { label: "All day", hours: [] },
  { label: "09–18", hours: hourRun(9, 18) },
  { label: "18–24", hours: hourRun(18, 24) },
  { label: "00–06", hours: hourRun(0, 6) },
];

function same(a: readonly number[], b: readonly number[]): boolean {
  return a.length === b.length && a.every((value, i) => value === b[i]);
}

/// Days a preset covers; "all" reaches back to the first activity in the archive.
function presetDays(range: Range, firstActive: Date | null): number {
  if (range !== "all") return range;
  if (firstActive === null) return 1;
  return Math.max(1, Math.ceil((Date.now() - firstActive.getTime()) / 86_400_000));
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  const id = useId();
  return (
    <div className="st-control">
      <span className="eyebrow" id={id}>
        {label}
      </span>
      <div className="st-segs" role="group" aria-labelledby={id}>
        {children}
      </div>
    </div>
  );
}

function Option(props: { pressed: boolean; onPick: () => void; children: ReactNode }) {
  return (
    <button type="button" className="st-seg" aria-pressed={props.pressed} onClick={props.onPick}>
      {props.children}
    </button>
  );
}

function DateGroup({ view, params, onParams }: Props) {
  const { from, to, days } = view.window;
  const span = spanText({ from: dayOf(from), to: dayOf(to) });
  return (
    <Group label={`Dates · ${span} · ${plural(days, "day")}`}>
      {RANGES.map(({ value, label }) => (
        <Option
          key={value}
          pressed={params.from === null && params.range === value}
          onPick={() =>
            onParams({
              ...params,
              range: value,
              from: null,
              to: null,
              bucket: bucketFor(presetDays(value, view.coverage.firstActive)),
            })
          }
        >
          {label}
        </Option>
      ))}
    </Group>
  );
}

function WeekdayGroup({ view, params, onParams }: Props) {
  const flags = view.selection.weekdays;
  const text = flags.every(Boolean)
    ? "all"
    : runsText(flags, (a, b) =>
        a === b ? WEEKDAY_NAMES[a] : `${WEEKDAY_NAMES[a]}–${WEEKDAY_NAMES[b]}`,
      );
  const workdays = same(params.weekdays, WORKDAYS);
  return (
    <Group label={`Weekdays · ${text}`}>
      <Option
        pressed={workdays}
        onPick={() => onParams({ ...params, weekdays: workdays ? [] : WORKDAYS })}
      >
        Mon–Fri
      </Option>
      {WEEKDAY_NAMES.map((day, index) => (
        <Option
          key={day}
          pressed={flags[index]}
          onPick={() => onParams({ ...params, weekdays: toggleIndex(params.weekdays, index, 7) })}
        >
          {day}
        </Option>
      ))}
    </Group>
  );
}

function HourGroup({ view, params, onParams }: Props) {
  const flags = view.selection.hours;
  const text = flags.every(Boolean)
    ? "all day"
    : runsText(flags, (a, b) => `${hourName(a)}–${hourName(b + 1)}`);
  return (
    <Group label={`Hours · ${text}`}>
      {HOUR_PRESETS.map(({ label, hours }) => (
        <Option
          key={label}
          pressed={same(params.hours, hours)}
          onPick={() => onParams({ ...params, hours })}
        >
          {label}
        </Option>
      ))}
    </Group>
  );
}

/// Toggles `name` in an "empty means every project" selection over the listed projects.
function toggleProject(
  selected: readonly string[],
  listed: readonly string[],
  name: string,
): string[] {
  const current = selected.length > 0 ? selected : listed;
  const next = current.includes(name)
    ? current.filter((entry) => entry !== name)
    : [...current, name];
  return listed.every((entry) => next.includes(entry)) ? [] : next.toSorted();
}

function Projects({ view, params, onParams }: Props) {
  const id = useId();
  const listed = view.projects.map((project) => project.name);
  return (
    <div className="st-control st-control-projects">
      <span className="eyebrow" id={id}>
        Projects
      </span>
      <div className="st-chips" role="group" aria-labelledby={id}>
        {view.projects.map((project) => (
          <button
            key={project.name}
            type="button"
            className="st-chip"
            aria-pressed={project.selected}
            onClick={() =>
              onParams({
                ...params,
                projects: toggleProject(params.projects, listed, project.name),
              })
            }
          >
            <span className="st-chip-dot" aria-hidden="true" />
            {project.name} <span className="st-sub">{project.plans}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/// The selection bar that stays at the top of the page.
export function Controls(props: Props) {
  const { params, onParams } = props;
  return (
    <div className="st-controls">
      <DateGroup {...props} />
      <WeekdayGroup {...props} />
      <HourGroup {...props} />
      <Group label="Measure">
        {UNITS.map(({ value, label }) => (
          <Option
            key={value}
            pressed={params.unit === value}
            onPick={() => onParams({ ...params, unit: value })}
          >
            {label}
          </Option>
        ))}
      </Group>
      <Group label="Lane">
        {LANES.map(({ value, label }) => (
          <Option
            key={value}
            pressed={params.lane === value}
            onPick={() => onParams({ ...params, lane: value })}
          >
            {label}
          </Option>
        ))}
      </Group>
      <Projects {...props} />
    </div>
  );
}
