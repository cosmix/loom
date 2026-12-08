import { useState, type MouseEvent } from "react";

import type { ConcurrencyPeak, ConcurrencyStep } from "@/lib/statistics/concurrency";
import { domain, share } from "@/lib/statistics/quota-axis";
import type { StatsView } from "@/lib/statistics/view";

import {
  AGENT_KINDS,
  agentAxis,
  kindsPresent,
  stepHolding,
  stepReading,
  stepUnder,
  timeTicks,
  type AgentKind,
} from "./agents-math";
import { cursorProps } from "./chart-cursor";
import "./statistics-insights.css";

type Span = [number, number];

interface Scale {
  stepSecs: number;
  cellSecs: number;
}

/// With this many columns or fewer each keeps a gap beside it and a rounded top.
const ROOMY_STEPS = 120;
/// Percent of the plot a column runs on under the axis, where the plot clips it: the rounded
/// corners of its foot never show.
const FOOT = 3;

/// A step's left edge and width in percent of the plot.
function slotOf(step: ConcurrencyStep, span: Span): { left: number; width: number } {
  return {
    left: share(step.at, span) * 100,
    width: (step.secs / Math.max(1, span[1] - span[0])) * 100,
  };
}

interface ColumnProps {
  step: ConcurrencyStep;
  kinds: readonly AgentKind[];
  top: number;
  span: Span;
  roomy: boolean;
}

/// One step's busiest moment, main agents on the axis. Drawn from the top kind down, each from
/// the axis to its own top, so a lower kind covers the foot of the one above it and only the
/// column's top is rounded.
function Column({ step, kinds, top, span, roomy }: ColumnProps) {
  const slot = slotOf(step, span);
  const width = slot.width * (roomy ? 0.8 : 1);
  const x = slot.left + (slot.width - width) / 2;
  let reach = step.peak.total;
  return kinds.toReversed().map((kind) => {
    const count = step.peak[kind];
    if (count === 0) return null;
    const height = (reach / top) * 100;
    const topmost = reach === step.peak.total;
    reach -= count;
    return (
      <rect
        key={kind}
        className={`st-kind-${kind}`}
        x={`${x}%`}
        y={`${100 - height}%`}
        width={`${width}%`}
        height={`${height + FOOT}%`}
        rx={topmost && roomy ? 2 : 0}
      />
    );
  });
}

interface MarkProps {
  steps: readonly ConcurrencyStep[];
  peak: ConcurrencyPeak;
  top: number;
  span: Span;
}

/// The overall peak named over its column. The shift by its own position keeps the label
/// inside the plot at either end.
function PeakMark({ steps, peak, top, span }: MarkProps) {
  const index = stepHolding(steps, peak.at);
  if (index < 0) return null;
  const slot = slotOf(steps[index], span);
  const center = slot.left + slot.width / 2;
  return (
    <span
      className="st-chart-mark"
      style={{
        left: `${center}%`,
        bottom: `${(peak.total / top) * 100}%`,
        transform: `translateX(-${center}%)`,
      }}
      aria-hidden="true"
    >
      peak {peak.total}
    </span>
  );
}

interface ReadingProps {
  step: ConcurrencyStep;
  kinds: readonly AgentKind[];
  scale: Scale;
  span: Span;
}

/// The step under the pointer or the keyboard cursor: a band over its column and its reading
/// above the plot. The slider's value text says the same to a screen reader.
function Reading({ step, kinds, scale, span }: ReadingProps) {
  const { when, count, split } = stepReading(step, kinds, scale);
  const slot = slotOf(step, span);
  const center = slot.left + slot.width / 2;
  return (
    <>
      <span
        className="st-chart-band"
        style={{ left: `${slot.left}%`, width: `${slot.width}%` }}
        aria-hidden="true"
      />
      <div
        className="st-chart-reading"
        data-testid="agents-reading"
        style={{ left: `${center}%`, transform: `translateX(-${center}%)` }}
        aria-hidden="true"
      >
        <span>
          <span className="st-strong">{count}</span>
          {split ? `: ${split}` : null}
        </span>
        <span className="st-sub">{when}</span>
      </div>
    </>
  );
}

/// Gridlines of the count axis, each labelled at the left.
function Gridlines({ axis }: { axis: { top: number; ticks: number[] } }) {
  return axis.ticks.map((at) => (
    <div key={at} className="st-gridline" style={{ bottom: `${(at / axis.top) * 100}%` }}>
      <span className="st-gridline-label">{at}</span>
    </div>
  ));
}

function TimeAxis({ window, span }: { window: StatsView["window"]; span: Span }) {
  return (
    <div className="st-time-ticks st-sub" aria-hidden="true">
      {timeTicks(window).map((tick, index) => (
        <span
          key={tick.at}
          data-minor={index % 2 === 1}
          style={{ left: `${share(tick.at, span) * 100}%` }}
        >
          {tick.label}
        </span>
      ))}
    </div>
  );
}

interface TableProps {
  steps: readonly ConcurrencyStep[];
  kinds: readonly AgentKind[];
  scale: Scale;
}

/// The chart as a table for a screen reader: every step with an agent working. The wrapper
/// does the hiding, since a table box ignores the clip of `sr-only`.
function StepTable({ steps, kinds, scale }: TableProps) {
  const split = kinds.length > 1 ? AGENT_KINDS.filter(({ key }) => kinds.includes(key)) : [];
  return (
    <div className="sr-only">
      <table>
        <caption>Agents at the busiest moment of each step</caption>
        <thead>
          <tr>
            <th scope="col">Step starts</th>
            <th scope="col">Agents</th>
            {split.map(({ key, label }) => (
              <th key={key} scope="col">
                {label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {steps.map((step) =>
            step.peak.total > 0 ? (
              <tr key={step.at}>
                <th scope="row">{stepReading(step, kinds, scale).when}</th>
                <td>{step.peak.total}</td>
                {split.map(({ key }) => (
                  <td key={key}>{step.peak[key]}</td>
                ))}
              </tr>
            ) : null,
          )}
        </tbody>
      </table>
    </div>
  );
}

function Legend({ kinds }: { kinds: readonly AgentKind[] }) {
  return (
    <ul className="st-legend" aria-label="Kinds of agent">
      {AGENT_KINDS.filter(({ key }) => kinds.includes(key)).map(({ key, label }) => (
        <li key={key}>
          <i className={`st-swatch st-kind-${key}`} aria-hidden="true" />
          {label}
        </li>
      ))}
    </ul>
  );
}

/// Agents working at once over the window: one stacked column per step, as tall as the step's
/// busiest moment. The slider over the plot reads one step at a time to the pointer and to the
/// keyboard.
export function AgentsChart({ view, peak }: { view: StatsView; peak: ConcurrencyPeak }) {
  const { steps, stepSecs, cellSecs } = view.concurrency;
  const [active, setActive] = useState<number | null>(null);
  const kinds = kindsPresent(steps);
  const scale = { stepSecs, cellSecs };
  const span = domain(view.window);
  const axis = agentAxis(peak.total);
  const column = { kinds, top: axis.top, span, roomy: steps.length <= ROOMY_STEPS };
  const shown = active !== null && active < steps.length ? active : null;
  const current = shown ?? Math.max(0, stepHolding(steps, peak.at));
  const reading = stepReading(steps[current], kinds, scale);
  const onMove = (event: MouseEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width > 0) setActive(stepUnder(steps, (event.clientX - box.left) / box.width));
  };

  return (
    <div className="st-agents-chart">
      <div className="st-agents-plot">
        <Gridlines axis={axis} />
        <svg role="img" aria-label={`Agents working at once, peak ${peak.total}`}>
          {steps.map((step) => (
            <Column key={step.at} step={step} {...column} />
          ))}
        </svg>
        <PeakMark steps={steps} peak={peak} top={axis.top} span={span} />
        {shown === null ? null : (
          <Reading step={steps[shown]} kinds={kinds} scale={scale} span={span} />
        )}
        <div
          className="st-chart-hit"
          {...cursorProps({
            label: "Agents at each step",
            count: steps.length,
            current,
            text: [`${reading.when}, ${reading.count}`, reading.split].filter(Boolean).join(": "),
            setActive,
          })}
          onMouseMove={onMove}
          onMouseLeave={() => setActive(null)}
        />
      </div>
      <TimeAxis window={view.window} span={span} />
      <Legend kinds={kinds} />
      <StepTable steps={steps} kinds={kinds} scale={scale} />
    </div>
  );
}
