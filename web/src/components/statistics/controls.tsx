import { useId, useRef, type ReactNode } from "react";

import { SelectionLine } from "@/components/statistics/selection-line";
import {
  bucketFor,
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

interface PanelProps extends Props {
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
];

/// Days a preset covers; "all" reaches back to the first activity in the archive.
function presetDays(range: Range, firstActive: Date | null): number {
  if (range !== "all") return range;
  if (firstActive === null) return 1;
  return Math.max(1, Math.ceil((Date.now() - firstActive.getTime()) / 86_400_000));
}

/// One labelled row: the label on the left, the options on the right.
function Row(props: {
  label: string;
  className: "st-segs" | "st-chips";
  after?: ReactNode;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className="st-row">
      <span className="st-sub" id={id}>
        {props.label}
      </span>
      <div className="st-row-body">
        <div className={props.className} role="group" aria-labelledby={id}>
          {props.children}
        </div>
        {props.after}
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

function DateRow({ view, params, onParams }: Props) {
  return (
    <Row label="Dates" className="st-segs">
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
    </Row>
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

function ProjectRow({ view, params, onParams }: Props) {
  const listed = view.projects.map((project) => project.name);
  if (listed.length === 0) return null;
  return (
    <Row label="Projects" className="st-chips">
      {view.projects.map((project) => (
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
    </Row>
  );
}

function MeasureRow({ params, onParams, ratesOpen, onToggleRates }: PanelProps) {
  const rateCard = (
    <button type="button" className="st-btn" aria-expanded={ratesOpen} onClick={onToggleRates}>
      Rate card
    </button>
  );
  return (
    <Row label="Measure" className="st-segs" after={rateCard}>
      {UNITS.map(({ value, label }) => (
        <Option
          key={value}
          pressed={params.unit === value}
          onPick={() => onParams({ ...params, unit: value })}
        >
          {label}
        </Option>
      ))}
    </Row>
  );
}

function LaneRow({ params, onParams }: Props) {
  return (
    <Row label="Lane" className="st-segs">
      {LANES.map(({ value, label }) => (
        <Option
          key={value}
          pressed={params.lane === value}
          onPick={() => onParams({ ...params, lane: value })}
        >
          {label}
        </Option>
      ))}
    </Row>
  );
}

/// The selection panel and, under it, the line that reads the selection back. The panel
/// scrolls away with the page; the line sticks (see `.st-line`).
export function Controls(props: PanelProps) {
  const panel = useRef<HTMLElement>(null);
  const reveal = () => {
    const first =
      panel.current?.querySelector<HTMLElement>('[aria-pressed="true"]') ??
      panel.current?.querySelector<HTMLElement>("button");
    first?.focus({ preventScroll: true });
    panel.current?.scrollIntoView?.({ block: "start" });
  };
  return (
    <>
      <section className="st-card st-panel" ref={panel} aria-label="Choose the selection">
        <div className="st-group">
          <span className="eyebrow">When</span>
          <DateRow {...props} />
        </div>
        <div className="st-group">
          <span className="eyebrow">What</span>
          <MeasureRow {...props} />
          <LaneRow {...props} />
          <ProjectRow {...props} />
        </div>
      </section>
      <SelectionLine
        view={props.view}
        params={props.params}
        onParams={props.onParams}
        onChangeSelection={reveal}
      />
    </>
  );
}
