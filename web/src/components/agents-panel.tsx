import { cn } from "cn";
import { useAtomValue } from "jotai/react";

import {
  AGENT_KINDS,
  agentTicks,
  agoText,
  axisLabels,
  countText,
  spanText,
  spanWords,
  stackSegments,
  workingBars,
  workingNow,
  workingPeak,
  workingWindowSecs,
  WORKING_BUCKETS,
  type WorkingBar,
} from "@/lib/agents-working";
import { snapshotAtom } from "@/state/atoms";

/// The chart's plot height in pixels; its width follows the container.
const PLOT_HEIGHT = 96;
const AXIS_LABEL = "absolute text-[11px] leading-none text-muted-foreground tabular-nums";
const TIME_POSITIONS = ["left-0", "left-1/2 -translate-x-1/2", "right-0"] as const;

const colorOf = (slot: number) => `var(--series-${slot})`;

/// Agents working right now and how that count moved over the chart's window (30 minutes at the usual
/// 30 s bucket),
/// stacked by kind. Renders nothing while the snapshot carries no token flow.
export function AgentsPanel() {
  const flow = useAtomValue(snapshotAtom)?.status.tokens;
  if (!flow) return null;
  const bars = workingBars(flow);
  const now = workingNow(bars);
  const { peak, secsAgo } = workingPeak(bars);
  const windowSecs = workingWindowSecs(flow);
  const windowWords = spanWords(windowSecs);
  const summary =
    `${countText(now.total, "agent")} working now: ` +
    `${AGENT_KINDS.map(({ key, singular }) => countText(now.counts[key], singular)).join(", ")}. ` +
    (secsAgo === null
      ? `No agent worked in the last ${windowWords}.`
      : `Peak in the last ${windowWords}: ${peak}, ${agoText(secsAgo)}.`);
  return (
    <section aria-label="Agents working" className="flex min-w-0 flex-col gap-3">
      <div className="flex items-baseline justify-between gap-2">
        <h2 className="eyebrow">Agents working</h2>
        <span className="text-xs text-muted-foreground">last {spanText(windowSecs)}</span>
      </div>
      <div className="flex flex-col gap-4 rounded-lg border border-hairline bg-card/60 p-4 shadow-xs">
        <div className="flex items-baseline gap-2">
          <span className="font-mono text-3xl leading-none font-normal tabular-nums">
            {now.total}
          </span>
          <span className="text-sm text-muted-foreground">working now</span>
        </div>
        <Split counts={now.counts} />
        <WorkingChart bars={bars} summary={summary} windowSecs={windowSecs} />
        <p className="text-xs text-muted-foreground">
          {secsAgo === null ? (
            "No agent worked in this window"
          ) : (
            <>
              Peak <span className="font-mono tabular-nums text-foreground">{peak}</span> ·{" "}
              {agoText(secsAgo)}
            </>
          )}
        </p>
      </div>
    </section>
  );
}

/// The split by kind, which doubles as the chart's legend; a kind at zero is muted.
function Split({ counts }: { counts: WorkingBar["counts"] }) {
  return (
    <ul aria-label="agents by kind" className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
      {AGENT_KINDS.map(({ key, label, slot }) => (
        <li
          key={key}
          className={cn(
            "flex items-center gap-1.5",
            counts[key] === 0 ? "text-muted-foreground/70" : "text-foreground",
          )}
        >
          <span
            aria-hidden="true"
            className="size-2 rounded-sm"
            style={{ background: colorOf(slot) }}
          />
          <span>{label}</span>
          <span className="font-mono tabular-nums">{counts[key]}</span>
        </li>
      ))}
    </ul>
  );
}

function WorkingChart({
  bars,
  summary,
  windowSecs,
}: {
  bars: WorkingBar[];
  summary: string;
  windowSecs: number;
}) {
  const ticks = agentTicks(Math.max(1, ...bars.map((bar) => bar.total)));
  const max = ticks[ticks.length - 1] ?? 1;
  const at = (value: number) => 100 - (value / max) * 100;
  return (
    <div className="relative pt-5 pb-5 pl-10">
      <span className="absolute top-0 left-0 text-[11px] leading-none text-muted-foreground">
        agents
      </span>
      <div className="relative">
        <svg
          role="img"
          aria-label={summary}
          width="100%"
          height={PLOT_HEIGHT}
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          className="block overflow-visible"
        >
          {ticks.map((tick) => (
            <line
              key={tick}
              x1={0}
              x2={100}
              y1={at(tick)}
              y2={at(tick)}
              stroke="var(--hairline)"
              strokeWidth={1}
              strokeDasharray={tick === 0 ? undefined : "2 4"}
              strokeOpacity={tick === 0 ? undefined : 0.7}
              vectorEffect="non-scaling-stroke"
            />
          ))}
          {bars.map((bar, index) => (
            <StackedBar key={bar.secsAgo} bar={bar} index={index} max={max} />
          ))}
        </svg>
        {ticks.map((tick) => (
          <span
            key={tick}
            aria-hidden="true"
            className={cn(AXIS_LABEL, "right-full -translate-y-1/2 pr-1.5")}
            style={{ top: `${at(tick)}%` }}
          >
            {tick}
          </span>
        ))}
        {axisLabels(windowSecs).map((text, index) => (
          <span
            key={TIME_POSITIONS[index]}
            aria-hidden="true"
            className={cn(AXIS_LABEL, "top-full pt-1", TIME_POSITIONS[index])}
          >
            {text}
          </span>
        ))}
      </div>
    </div>
  );
}

function StackedBar({ bar, index, max }: { bar: WorkingBar; index: number; max: number }) {
  const detail = AGENT_KINDS.filter(({ key }) => bar.counts[key] > 0)
    .map(({ key, singular }) => countText(bar.counts[key], singular))
    .join(", ");
  return (
    <g>
      <title>{`${agoText(bar.secsAgo)} · ${countText(bar.total, "agent")}${detail ? ` (${detail})` : ""}`}</title>
      {stackSegments(bar.counts, max).map(({ key, slot, count, y, height }) => (
        <rect
          key={key}
          data-kind={key}
          data-count={count}
          x={((index + 0.1) * 100) / WORKING_BUCKETS}
          y={y}
          width={(0.8 * 100) / WORKING_BUCKETS}
          height={height}
          fill={colorOf(slot)}
        />
      ))}
    </g>
  );
}
