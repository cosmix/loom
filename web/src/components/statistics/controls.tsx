import { useRef, type ReactNode } from "react";

import { DateStrip, type SelectionProps } from "@/components/statistics/date-strip";
import { HourBars, WeekdayBars } from "@/components/statistics/profile-bars";
import { SelectionLine } from "@/components/statistics/selection-line";
import { usePanelOut } from "@/components/statistics/use-panel-out";
import {
  bucketFor,
  DEFAULT_PARAMS,
  type Lane,
  type Range,
  type StatsParams,
  type Unit,
} from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

interface PanelProps extends SelectionProps {
  ratesOpen: boolean;
  onToggleRates: () => void;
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
  { value: "agy", label: "Agy" },
];

/// Days a preset covers; "all" reaches back to the first activity in the archive.
function presetDays(range: Range, firstActive: Date | null): number {
  if (range !== "all") return range;
  if (firstActive === null) return 1;
  return Math.max(1, Math.ceil((Date.now() - firstActive.getTime()) / 86_400_000));
}

/// The dates, weekdays, hours, projects and lane back to what a fresh page shows.
/// The measure and the comparison are choices about how to read the figures and stay.
export function resetSelection(params: StatsParams): StatsParams {
  const { range, from, to, bucket, weekdays, hours, projects, lane } = DEFAULT_PARAMS;
  return { ...params, range, from, to, bucket, weekdays, hours, projects, lane };
}

/// One set of options. The options say what they set; the name is for a screen reader.
function Options(props: { name: string; className: "st-segs" | "st-chips"; children: ReactNode }) {
  return (
    <div className={props.className} role="group" aria-label={props.name}>
      {props.children}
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

/// The usual spans of dates, each ending today. The grips on the daily strip set any other.
function DateShortcuts({ view, params, onParams }: SelectionProps) {
  return (
    <Options name="Date shortcuts" className="st-segs">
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
    </Options>
  );
}

function Measures({ params, onParams }: SelectionProps) {
  return (
    <Options name="Measure" className="st-segs">
      {UNITS.map(({ value, label }) => (
        <Option
          key={value}
          pressed={params.unit === value}
          onPick={() => onParams({ ...params, unit: value })}
        >
          {label}
        </Option>
      ))}
    </Options>
  );
}

function Lanes({ params, onParams }: SelectionProps) {
  return (
    <Options name="Lane" className="st-segs">
      {LANES.map(({ value, label }) => (
        <Option
          key={value}
          pressed={params.lane === value}
          onPick={() => onParams({ ...params, lane: value })}
        >
          {label}
        </Option>
      ))}
    </Options>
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

/// The window's projects, then the chosen ones with nothing in it (as empty, pressed chips): a
/// filter the page cannot show would otherwise stay on with no way to turn it off here.
function chipsOf({ view, params }: SelectionProps): StatsView["projects"] {
  const listed = new Set(view.projects.map((project) => project.name));
  const absent = params.projects
    .filter((name) => !listed.has(name))
    .map((name) => ({ name, plans: 0, selected: true }));
  return [...view.projects, ...absent];
}

function Projects(props: SelectionProps) {
  const { params, onParams } = props;
  const chips = chipsOf(props);
  const listed = chips.map((project) => project.name);
  if (listed.length === 0) return null;
  return (
    <Options name="Projects" className="st-chips">
      {chips.map((project) => (
        <button
          key={project.name}
          type="button"
          className="st-chip"
          aria-pressed={project.selected}
          title={project.name}
          onClick={() =>
            onParams({ ...params, projects: toggleProject(params.projects, listed, project.name) })
          }
        >
          <span className="st-chip-dot" aria-hidden="true" />
          <span className="st-chip-name">{project.name}</span>{" "}
          <span className="st-sub">{project.plans}</span>
        </button>
      ))}
    </Options>
  );
}

/// The comparison with the period before, or the reason there is none. The line under the
/// panel names the period (`CompareNote`).
function CompareToggle({ view, params, onParams }: SelectionProps) {
  if (view.comparison.state === "all") {
    // "All" starts at the first activity, so no period lies before it.
    return (
      <button type="button" className="st-btn" aria-pressed={false} disabled>
        No period before All
      </button>
    );
  }
  return (
    <button
      type="button"
      className="st-btn"
      aria-pressed={params.compare}
      aria-label="Compare with the period before"
      onClick={() => onParams({ ...params, compare: !params.compare })}
    >
      Compare
    </button>
  );
}

/// How the figures are read (comparison, rates) and the way back to a fresh selection.
function Actions(props: PanelProps) {
  const { params, onParams, ratesOpen, onToggleRates } = props;
  return (
    <div className="st-panel-end">
      <CompareToggle {...props} />
      <button type="button" className="st-btn" aria-expanded={ratesOpen} onClick={onToggleRates}>
        Rate card
      </button>
      <button
        type="button"
        className="st-btn st-btn-quiet"
        onClick={() => onParams(resetSelection(params))}
      >
        Reset selection
      </button>
    </div>
  );
}

/// The selection panel: the three time charts carry the dates, weekdays and hours, and the row
/// under them holds the shortcuts and what is counted. The panel scrolls away with the page;
/// the strip after it stays in view (see `.st-line`).
export function Controls(props: PanelProps) {
  const { view, params, onParams } = props;
  const selection = { view, params, onParams };
  const panel = useRef<HTMLElement>(null);
  const out = usePanelOut(panel);
  // The panel's first control is the first grip of the dates.
  const focusPanel = () =>
    panel.current?.querySelector<HTMLElement>("input, button")?.focus({ preventScroll: true });
  const reveal = () => {
    focusPanel();
    panel.current?.scrollIntoView?.({ block: "start" });
  };
  return (
    <>
      <section className="st-card st-panel" ref={panel} aria-label="Choose the selection">
        <div className="st-panel-views">
          <DateStrip {...selection} />
          <WeekdayBars {...selection} />
          <HourBars {...selection} />
        </div>
        <div className="st-panel-row">
          <DateShortcuts {...selection} />
          <Measures {...selection} />
          <Lanes {...selection} />
          <Projects {...selection} />
          <Actions {...props} />
        </div>
      </section>
      <SelectionLine {...selection} shown={out} onChangeSelection={reveal} onHide={focusPanel} />
    </>
  );
}
