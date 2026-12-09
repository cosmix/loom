import { formatSpan } from "@/components/plan-overview/plan-math";
import type { ConcurrencyPeak } from "@/lib/statistics/concurrency";
import { plural } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

import { AgentsChart } from "./agents-chart";
import {
  highLevel,
  kindsPresent,
  kindsText,
  lengthText,
  levelRanges,
  rangeLabel,
  splitText,
  whenText,
  type AgentKind,
  type LevelRange,
} from "./agents-math";
import { Figures, type Figure } from "./figures";
import { formatShare } from "./format";
import "./statistics-insights.css";

type Working = StatsView["concurrency"];

/// How many of the selected plans carry an agents series. Every figure of the section counts
/// those plans alone, so the sentence always shows.
export function coverageText({ plans, skipped }: Working): string {
  const total = plans.withSeries + plans.withoutSeries;
  const left =
    skipped > 0
      ? `; the server left out the series of ${plural(skipped, "archived plan")}, unreadable or over its size limit`
      : "";
  if (total === 0) return `No plans in this selection${left}.`;
  if (plans.withSeries === 0) {
    const none =
      total === 1
        ? "The one plan in this selection has no record of its agents over time"
        : `None of the ${total} plans in this selection has a record of its agents over time`;
    return `${none}${left}. Plans archived before the series was recorded do not carry one.`;
  }
  if (plans.withSeries < total) {
    return `Recorded for ${plans.withSeries} of the ${total} plans in this selection${left}.`;
  }
  const all = total === 1 ? "the one plan" : `all ${total} plans`;
  return `Recorded for ${all} in this selection${left}.`;
}

/// What the chart draws: the kinds in it and what one column stands for.
function chartText({ stepSecs, cellSecs }: Working, kinds: readonly AgentKind[]): string {
  const column =
    stepSecs > cellSecs
      ? `the busiest ${lengthText(cellSecs)} of ${lengthText(stepSecs)}`
      : lengthText(cellSecs);
  return `${kindsText(kinds)} across every plan. Each column is ${column}.`;
}

/// A share of the working time; a sliver still reads as some.
function shareText(fraction: number): string {
  return fraction > 0 && fraction < 0.005 ? "under 1%" : formatShare(fraction);
}

function figures(
  working: Working,
  peak: ConcurrencyPeak,
  kinds: readonly AgentKind[],
  ranges: readonly LevelRange[],
): Figure[] {
  const across = peak.plans === 1 ? "in 1 plan" : `across ${peak.plans} plans`;
  const split = splitText(peak, kinds);
  const high = highLevel(ranges);
  const worked = formatSpan(working.workingSecs);
  return [
    {
      label: "Peak",
      value: String(peak.total),
      detail: [`${whenText(peak.at)}${split ? `: ${split}` : ""}`, across].join(", "),
    },
    {
      label: "Usual while working",
      value: (working.meanWhileWorking ?? 0).toFixed(1),
      detail: "agents on average while at least one was working",
    },
    high
      ? {
          label: `With ${high.from} or more`,
          value: formatSpan(high.secs),
          detail: `${shareText(high.secs / working.workingSecs)} of the ${worked} agents were working`,
        }
      : { label: "Time working", value: worked, detail: "with at least one agent working" },
  ];
}

/// Time spent at each level of concurrency, one bar per range on the longest range's scale.
function Levels({ ranges }: { ranges: readonly LevelRange[] }) {
  const longest = ranges.reduce((most, range) => Math.max(most, range.secs), 0);
  return (
    <div className="st-levels">
      <span className="eyebrow" id="st-levels-title">
        Time at each level
      </span>
      <ul aria-labelledby="st-levels-title">
        {ranges.map((range) => (
          <li key={range.from}>
            <span className="st-sub">
              {rangeLabel(range)}
              <span className="sr-only"> agents at once: </span>
            </span>
            <div className="st-hbar" aria-hidden="true">
              <span
                className="st-kind-main"
                style={{ width: `${longest > 0 ? (range.secs / longest) * 100 : 0}%` }}
              />
            </div>
            <span className="st-level-time">{formatSpan(range.secs)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/// How many agents the selected plans had working at once: the peak, the usual level, the
/// time at each level and the window step by step. Without a series there is nothing to draw,
/// and the section says so in place of empty axes.
export function AgentsWorking({ view }: { view: StatsView }) {
  const working = view.concurrency;
  const { peak } = working;
  const kinds = kindsPresent(working.steps);
  const ranges = levelRanges(working.levels);
  const coverage = coverageText(working);
  return (
    <section className="st-card" aria-labelledby="st-agents-title">
      <h3 id="st-agents-title" className="st-title">
        Agents working at the same time
      </h3>
      {peak ? (
        <>
          <p className="st-sub">
            {chartText(working, kinds)} {coverage}
          </p>
          <div className="st-agents">
            <Figures label="Agents at once" items={figures(working, peak, kinds, ranges)} />
            <AgentsChart view={view} peak={peak} />
            <Levels ranges={ranges} />
          </div>
        </>
      ) : (
        <p className="st-empty-line">
          {working.plans.withSeries > 0
            ? `${coverage} None of their agents worked in the selected time and lane.`
            : coverage}
        </p>
      )}
    </section>
  );
}
