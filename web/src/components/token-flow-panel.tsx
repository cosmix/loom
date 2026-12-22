import { cn } from "cn";
import { useAtomValue } from "jotai/react";
import { InfoIcon } from "lucide-react";
import { useMemo } from "react";

import type { StageFlow, TokenUsage } from "@/api/schema";
import { TokenModels } from "@/components/token-models";
import { assignSwatches, swatchColor } from "@/lib/model-color";
import {
  compactTokens,
  costShares,
  fresh,
  lastValues,
  maxOf,
  weightsText,
  wholePercents,
} from "@/lib/tokens";
import { snapshotAtom } from "@/state/atoms";

/// The chart's plot height in pixels; its width follows the container.
const PLOT_HEIGHT = 96;
const POINTS = 60;
const TICKS = [0, 0.5, 1] as const;
const AXIS_LABEL = "absolute text-[11px] leading-none text-muted-foreground";
const TIME_LABELS = [
  { text: "−30m", position: "left-0" },
  { text: "−15m", position: "left-1/2 -translate-x-1/2" },
  { text: "now", position: "right-0" },
] as const;

const MIX: ReadonlyArray<{
  key: keyof TokenUsage;
  label: string;
  color: string;
  hint?: string;
}> = [
  {
    key: "input",
    label: "uncached input",
    color: "var(--tone-executing)",
    hint: "Input tokens neither read from nor written to the prompt cache. Claude Code caches almost every prompt, so this stays at a few tokens per API call.",
  },
  { key: "cache_write", label: "cache write", color: "var(--tone-warning)" },
  { key: "output", label: "output", color: "var(--tone-completed)" },
  { key: "cache_read", label: "cache read", color: "var(--series-5)" },
];

/// The plan's token flow: the fresh rate, a stacked chart of each stage's last
/// 30 minutes, the token mix and the by-model breakdown. Renders nothing while
/// the snapshot carries no token flow.
export function TokenFlowPanel() {
  const status = useAtomValue(snapshotAtom)?.status;
  const flow = status?.tokens;
  const colors = useStageColors(status?.stages.map((stage) => stage.id) ?? [], flow?.stages ?? []);
  if (!status || !flow) return null;
  return (
    <section aria-label="Token flow" className="flex min-w-0 flex-col gap-3">
      <div className="flex items-baseline justify-between gap-2">
        <h2 className="eyebrow">Token flow</h2>
        <span className="text-xs text-muted-foreground">5 min avg</span>
      </div>
      <div className="flex flex-col gap-4 rounded-lg border border-hairline bg-card/60 p-4 shadow-xs">
        <div className="flex items-baseline gap-2">
          <span className="font-mono text-3xl leading-none font-normal tabular-nums">
            {compactTokens(fresh(flow.plan.rate))}
          </span>
          <span className="text-sm text-muted-foreground">fresh / min</span>
        </div>
        <StageChart stages={flow.stages} colors={colors} />
        <Mix rate={flow.plan.rate} />
        <TokenModels flow={flow} />
      </div>
    </section>
  );
}

/// Assign across the plan so stages entering or leaving the window keep their
/// colours. Only repeat the perceptual search when the set of IDs changes.
function useStageColors(planIds: string[], stages: StageFlow[]) {
  const ids = [...new Set([...planIds, ...stages.map((stage) => stage.stage_id)])].sort();
  const key = JSON.stringify(ids);
  return useMemo(() => {
    const swatches = assignSwatches(JSON.parse(key) as string[], new Map());
    return new Map([...swatches].map(([id, swatch]) => [id, swatchColor(swatch)]));
  }, [key]);
}

const plotY = (value: number, max: number) => 100 - (value / max) * 100;

interface StageBar {
  total: number;
  segments: { id: string; value: number; top: number }[];
}

function stageBars(stages: StageFlow[]) {
  const bars = Array.from({ length: POINTS }, (): StageBar => ({ total: 0, segments: [] }));
  for (const stage of stages) {
    lastValues(stage.series, POINTS).forEach((value, index) => {
      if (!value) return;
      const bar = bars[index]!;
      bar.total += value;
      bar.segments.push({ id: stage.stage_id, value, top: bar.total });
    });
  }
  return bars;
}

function StageChart({ stages, colors }: { stages: StageFlow[]; colors: Map<string, string> }) {
  const bars = stageBars(stages);
  const max = maxOf(
    bars.map((bar) => bar.total),
    1,
  );
  return (
    <div className="flex flex-col gap-2">
      {/* The bars are drawn in a stretched 100 x 100 box at a fixed pixel
          height; every label is HTML positioned by percentage, so text keeps
          its size at any width instead of scaling with the svg. */}
      <div className="relative pt-5 pb-5 pl-10">
        <span className="absolute top-0 left-0 text-[11px] leading-none text-muted-foreground">
          per 30 s
        </span>
        <div className="relative">
          <BarPlot bars={bars} max={max} colors={colors} />
          <AxisLabels max={max} />
        </div>
      </div>
      <StageLegend stages={stages} colors={colors} />
    </div>
  );
}

function BarPlot({
  bars,
  max,
  colors,
}: {
  bars: StageBar[];
  max: number;
  colors: Map<string, string>;
}) {
  return (
    <svg
      role="img"
      aria-label="fresh tokens per stage, last 30 min"
      width="100%"
      height={PLOT_HEIGHT}
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
      className="block overflow-visible"
    >
      <GridLines max={max} />
      {bars.map(({ segments, total }, index) => (
        <g key={index}>
          {segments.map(({ id, value, top }) => (
            <rect
              key={id}
              data-stage={id}
              x={((index + 0.1) * 100) / POINTS}
              y={plotY(top, max)}
              width={(0.8 * 100) / POINTS}
              height={(value / max) * 100}
              fill={colors.get(id)}
            >
              <title>{`${id} · ${value} of ${total} fresh tokens`}</title>
            </rect>
          ))}
        </g>
      ))}
    </svg>
  );
}

/// The baseline is a solid hairline; the upper ticks are dashed and fainter.
function GridLines({ max }: { max: number }) {
  return TICKS.map((tick) => (
    <line
      key={tick}
      x1={0}
      x2={100}
      y1={plotY(max * tick, max)}
      y2={plotY(max * tick, max)}
      stroke="var(--hairline)"
      strokeWidth={1}
      strokeDasharray={tick === 0 ? undefined : "2 4"}
      strokeOpacity={tick === 0 ? undefined : 0.7}
      vectorEffect="non-scaling-stroke"
    />
  ));
}

/// The value labels left of the plot and the time labels under it, positioned
/// against the plot's own box.
function AxisLabels({ max }: { max: number }) {
  return (
    <>
      {TICKS.map((tick) => (
        <span
          key={tick}
          className={cn(AXIS_LABEL, "right-full -translate-y-1/2 pr-1.5 tabular-nums")}
          style={{ top: `${plotY(max * tick, max)}%` }}
        >
          {compactTokens(max * tick)}
        </span>
      ))}
      {TIME_LABELS.map(({ text, position }) => (
        <span key={text} className={cn(AXIS_LABEL, "top-full pt-1", position)}>
          {text}
        </span>
      ))}
    </>
  );
}

function StageLegend({ stages, colors }: { stages: StageFlow[]; colors: Map<string, string> }) {
  return (
    <ul className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {stages.map((stage) => (
        <li key={stage.stage_id} className="flex items-center gap-1.5">
          <span
            aria-hidden="true"
            className="size-2 rounded-sm"
            style={{ background: colors.get(stage.stage_id) }}
          />
          <span className="font-mono">{stage.stage_id}</span>
        </li>
      ))}
    </ul>
  );
}

function Mix({ rate }: { rate: TokenUsage }) {
  const cost = costShares(rate);
  const shares = MIX.map(({ key }) => cost[key]);
  const percents = shares.some((share) => share > 0) ? wholePercents(shares) : shares;
  return (
    <div className="@container flex flex-col gap-3 border-t border-hairline pt-3">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h3 className="eyebrow">By type</h3>
        <span className="text-xs text-muted-foreground" title={weightsText()}>
          1 tile = 1% of cost
          <span className="sr-only"> using {weightsText()}</span>
        </span>
      </div>
      <CostTiles shares={shares} />
      <dl
        aria-label="token mix per minute, weighted by cost"
        className="grid gap-x-6 gap-y-2 @min-[36rem]:grid-cols-2"
      >
        {MIX.map(({ key, label, color, hint }, index) => (
          <div key={key} className="grid grid-cols-[1fr_auto_4ch] items-center gap-x-3">
            <dt className="text-xs text-muted-foreground" title={hint}>
              <span
                aria-hidden="true"
                className="mr-2 inline-block size-2 rounded-xs"
                style={{ backgroundColor: color }}
              />
              <span>{label}</span>
              {hint && <InfoIcon aria-hidden="true" className="ml-1 inline size-3" />}
              {hint && <span className="sr-only"> {hint}</span>}
            </dt>
            <dd className="font-mono text-sm leading-tight wrap-anywhere tabular-nums">
              {compactTokens(rate[key])}
              <span className="text-xs text-muted-foreground">/m</span>
            </dd>
            <CostLabel share={cost[key]} rounded={percents[index]} />
          </div>
        ))}
      </dl>
    </div>
  );
}

/// Keep tiny nonzero shares distinguishable from idle types even when rounded.
function CostLabel({ share, rounded }: { share: number; rounded: number }) {
  const percent = share * 100;
  const label = percent > 0 && percent < 1 ? "<1" : percent > 99 && percent < 100 ? ">99" : rounded;
  return (
    <dd className="text-right font-mono text-sm tabular-nums">
      {label}%<span className="sr-only"> of weighted cost</span>
    </dd>
  );
}

/// Each tile covers [index, index + 1) percentage points. Split boundary
/// tiles so small shares remain visible even when the legend rounds down.
function CostTiles({ shares }: { shares: number[] }) {
  let end = 0;
  const ranges = MIX.map(({ key, color }, i) => {
    const start = end;
    end += 100 * shares[i];
    return { key, color, start, end };
  });
  return (
    <div
      aria-hidden="true"
      className="grid grid-cols-20 grid-rows-5 gap-[3px] h-[clamp(5rem,32cqi,8rem)]"
    >
      {Array.from({ length: 100 }, (_, index) => (
        <div key={index} className="flex overflow-hidden rounded-[3px] bg-muted">
          {ranges.map(({ key, color, start, end }) => {
            const width = Math.min(end, index + 1) - Math.max(start, index);
            return (
              width > 0 && (
                <span
                  key={key}
                  data-token-type={key}
                  style={{ width: `${100 * width}%`, backgroundColor: color }}
                />
              )
            );
          })}
        </div>
      ))}
    </div>
  );
}
