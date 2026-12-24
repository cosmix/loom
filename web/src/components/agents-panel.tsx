import { cn } from "cn";
import { useAtomValue } from "jotai/react";
import { MountainIcon } from "lucide-react";
import { useId } from "react";

import type { TokenFlow } from "@/api/schema";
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
import "./agents-panel.css";

/// The chart's plot height in pixels; its width follows the container.
const PLOT_HEIGHT = 96;
const AXIS_LABEL = "absolute text-[11px] leading-none text-muted-foreground tabular-nums";
const TIME_POSITIONS = ["left-0", "left-1/2 -translate-x-1/2", "right-0"] as const;

const colorOf = (slot: number) => `var(--series-${slot})`;

/// Run-wide concurrency above the recent window of agent counts by kind.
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
    <section aria-label="Agents working" className="agents-panel flex min-w-0 flex-col gap-3">
      <h2 className="eyebrow">Agents working</h2>
      <div className="agent-content flex flex-col gap-4 rounded-lg border border-hairline bg-card/60 p-4 shadow-xs">
        <div className="flex flex-col gap-4">
          <AgentHeader now={now.total} run={flow.plan.concurrency} />
          <Split counts={now.counts} />
        </div>
        <div className="flex min-w-0 flex-col gap-4">
          <WorkingChart bars={bars} summary={summary} windowSecs={windowSecs} />
          <div className="flex flex-wrap items-baseline justify-between gap-1 text-xs text-muted-foreground">
            <p>
              {secsAgo === null ? (
                "No agent worked in this window"
              ) : (
                <>
                  Peak <span className="font-mono tabular-nums text-foreground">{peak}</span> ·{" "}
                  {agoText(secsAgo)}
                </>
              )}
            </p>
            <span>last {spanText(windowSecs)}</span>
          </div>
        </div>
      </div>
    </section>
  );
}

type Run = TokenFlow["plan"]["concurrency"];

function AgentHeader({ now, run }: { now: number; run: Run }) {
  return (
    <div role="group" aria-label="Agent concurrency" className="agent-header">
      <dl>
        <div
          className="agent-dial"
          title="Running subagents and workers, and sessions that used tokens in the last 30 to 60 s"
        >
          <dt>working now</dt>
          <dd>
            <span className="font-mono text-3xl tabular-nums">{now}</span>
          </dd>
        </div>
        <div className="agent-reading" title="Average agents during active intervals of this run">
          <dt>
            <span aria-hidden="true" className="size-2 rotate-45 rounded-[1px] bg-(--accent-ink)" />
            Run avg<span className="sr-only"> while active</span>
          </dt>
          <dd>{run?.mean_while_working.toFixed(1) ?? "—"}</dd>
        </div>
        <div className="agent-reading">
          <dt>
            <MountainIcon aria-hidden="true" size={14} className="text-(--series-5)" />
            Run peak
          </dt>
          <dd>{run?.peak ?? "—"}</dd>
        </div>
      </dl>
      {run && <ConcurrencyDial now={now} run={run} />}
    </div>
  );
}

const DIVISIONS = 48;
const angle = (ratio: number) => -116 + 232 * ratio;

/// The outer diamond marks the active mean independently of the illuminated ticks.
function ConcurrencyDial({ now, run }: { now: number; run: NonNullable<Run> }) {
  const gradient = useId();
  const fraction = Math.min(1, now / run.peak);
  const lit = Math.round(fraction * DIVISIONS);
  return (
    <svg aria-hidden="true" className="agent-arc" viewBox="0 0 160 116">
      <defs>
        <linearGradient id={gradient} gradientUnits="userSpaceOnUse" x1="13" x2="147">
          <stop stopColor="var(--tone-queued)" />
          <stop offset="0.5" stopColor="var(--tone-executing)" />
          <stop offset="1" stopColor="var(--series-5)" />
        </linearGradient>
      </defs>
      <g stroke={`url(#${gradient})`} strokeWidth="3.1" strokeLinecap="round">
        {Array.from({ length: DIVISIONS }, (_, i) => {
          const radians = (angle((i + 0.5) / DIVISIONS) * Math.PI) / 180;
          const x = Math.sin(radians);
          const y = -Math.cos(radians);
          return (
            <line
              key={i}
              x1={80 + 55 * x}
              y1={80 + 55 * y}
              x2={80 + 66 * x}
              y2={80 + 66 * y}
              stroke={i < lit ? undefined : "var(--muted-foreground)"}
              strokeOpacity={i < lit ? 1 : 0.22}
              className="motion-safe:transition-colors"
            />
          );
        })}
      </g>
      <g transform={`rotate(${angle(run.mean_while_working / run.peak)} 80 80)`}>
        <path d="M80 1 L85 6 L80 11 L75 6Z" fill="var(--accent-ink)" />
      </g>
    </svg>
  );
}

/// The split by kind, which doubles as the chart's legend; a kind at zero is muted.
function Split({ counts }: { counts: WorkingBar["counts"] }) {
  return (
    <ul
      aria-label="agents by kind"
      className="grid grid-cols-2 gap-x-5 gap-y-1.5 border-y border-hairline py-2.5 text-xs"
    >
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
          <span className="ml-auto font-mono tabular-nums">{counts[key]}</span>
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
