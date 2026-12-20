import type {
  AgentFlow,
  ModelUsage,
  QuotaLeft,
  StageFlow,
  TokenFlow,
  TokenUsage,
} from "@/api/schema";
import type { Tone } from "@/lib/format";

export function isCodexLane(agent: AgentFlow): boolean {
  return agent.kind === "codex";
}

/// The vendor whose model runs an agent.
export type Provider = "claude" | "openai" | "agy";

export function laneProvider(agent: AgentFlow): Provider {
  if (agent.kind === "agy") return "agy";
  return isCodexLane(agent) ? "openai" : "claude";
}

/// Every kind of token in `u` (none for no usage).
export function sumTokens(u: TokenUsage | null): number {
  return u ? u.input + u.cache_write + u.cache_read + u.output : 0;
}

export function fresh(u: TokenUsage): number {
  return u.input + u.cache_write + u.output;
}

/// The largest of `values`, at least `floor`. A loop, not `Math.max(...values)`:
/// spreading a long series into arguments throws a RangeError.
export function maxOf(values: readonly number[], floor = 0): number {
  let max = floor;
  for (const value of values) if (value > max) max = value;
  return max;
}

/// `series` left-padded with zeros to `length`; a longer series is returned whole.
export function padLeft(series: readonly number[], length: number): number[] {
  return [...Array<number>(Math.max(0, length - series.length)).fill(0), ...series];
}

/// The last `length` values of `series`, left-padded with zeros: an idle or
/// young series carries fewer values than a sparkline or chart draws, and
/// unpadded it would stretch across the full width.
export function lastValues(series: readonly number[], length: number): number[] {
  return padLeft(series.slice(-length), length);
}

export function compactTokens(n: number): string {
  if (n < 1000) return String(Math.floor(n));
  if (n < 100000) return `${(Math.floor(n / 100) / 10).toFixed(1)}k`;
  if (n < 1000000) return `${Math.floor(n / 1000)}k`;
  return `${(Math.floor(n / 10000) / 100).toFixed(2)}M`;
}

export function cacheHitPercent(u: TokenUsage): number | null {
  const denominator = u.cache_read + u.input + u.cache_write;
  return denominator === 0 ? null : (u.cache_read / denominator) * 100;
}

/// Price of one token of each kind, relative to an uncached input token
/// (cache read 0.1x, cache write 1.25x, output 5x). The weights are the usual
/// ratios across models, so the shares stay meaningful without a price table.
export const COST_WEIGHT: Readonly<Record<keyof TokenUsage, number>> = {
  input: 1,
  cache_write: 1.25,
  output: 5,
  cache_read: 0.1,
};

/// The weights as caption text, in the order the cost is read: input, cache write,
/// output, cache read.
export function weightsText(): string {
  const { input, cache_write, output, cache_read } = COST_WEIGHT;
  return `input ×${input}, cache write ×${cache_write}, output ×${output}, cache read ×${cache_read}`;
}

/// `weighted` in whole twentieths (every weight is a multiple of 0.05), so sums of
/// many usages are exact integers and equal costs tie exactly, as the terminal's do.
function weightedTwentieths(u: TokenUsage): number {
  return (
    u.input * Math.round(COST_WEIGHT.input * 20) +
    u.cache_write * Math.round(COST_WEIGHT.cache_write * 20) +
    u.output * Math.round(COST_WEIGHT.output * 20) +
    u.cache_read * Math.round(COST_WEIGHT.cache_read * 20)
  );
}

/// The usage's relative cost: each kind of token times its `COST_WEIGHT`.
export function weighted(u: TokenUsage): number {
  return (
    u.input * COST_WEIGHT.input +
    u.cache_write * COST_WEIGHT.cache_write +
    u.output * COST_WEIGHT.output +
    u.cache_read * COST_WEIGHT.cache_read
  );
}

/// Each kind's share (0 to 1) of the usage's relative cost. Raw token counts put
/// cache reads at 99% of every bar; weighting by price shows where the spend goes.
/// All zeros when the usage carries no cost.
export function costShares(u: TokenUsage): Record<keyof TokenUsage, number> {
  const total = weighted(u);
  if (total === 0) return { input: 0, cache_write: 0, output: 0, cache_read: 0 };
  return {
    input: (u.input * COST_WEIGHT.input) / total,
    cache_write: (u.cache_write * COST_WEIGHT.cache_write) / total,
    output: (u.output * COST_WEIGHT.output) / total,
    cache_read: (u.cache_read * COST_WEIGHT.cache_read) / total,
  };
}

export function stageFlow(flow: TokenFlow | undefined, stageId: string): StageFlow | undefined {
  return flow?.stages.find((stage) => stage.stage_id === stageId);
}

export function agentLabel(a: AgentFlow): string {
  if (a.kind === "main") return "main session";
  if (a.kind === "codex") return a.unit_id ?? "codex job";
  if (a.kind === "agy") return a.unit_id ?? "agy job";
  return a.agent_type ?? "subagent";
}

/// The members one agent spawned: how many, and their fresh tokens.
export interface Team {
  members: number;
  fresh: number;
}

/// The agent's `parent` when it names another agent among `ids`, else null.
export function parentAmong({ id, parent }: AgentFlow, ids: ReadonlySet<string>): string | null {
  return parent !== null && parent !== id && ids.has(parent) ? parent : null;
}

/// Each spawning agent's team, keyed by its id. Direct members only; a `parent`
/// naming no other agent of `agents` counts for nobody.
export function agentTeams(agents: readonly AgentFlow[]): Map<string, Team> {
  const ids = new Set(agents.map((agent) => agent.id));
  const teams = new Map<string, Team>();
  for (const agent of agents) {
    const parent = parentAmong(agent, ids);
    if (parent === null) continue;
    const team = teams.get(parent) ?? { members: 0, fresh: 0 };
    team.members += 1;
    team.fresh += fresh(agent.total);
    teams.set(parent, team);
  }
  return teams;
}

export function quotaLeftText(q: QuotaLeft): { text: string; tone: Tone } | null {
  if (q.lasts_to_reset) return { text: "lasts to reset", tone: "dimmed" };
  const minutes = q.minutes_left;
  if (minutes === null) return null;
  const duration =
    minutes >= 60
      ? `${Math.floor(minutes / 60)}h${String(minutes % 60).padStart(2, "0")}m`
      : `${minutes}m`;
  return { text: `~${duration} left`, tone: minutes < 30 ? "blocked" : "warning" };
}

export function modelRates(flow: TokenFlow): Array<{ model: string; perMinute: number }> {
  const rates = new Map<string, number>();
  for (const stage of flow.stages) {
    for (const agent of stage.agents) {
      const model = agent.model ?? "unknown";
      rates.set(model, (rates.get(model) ?? 0) + fresh(agent.rate));
    }
  }
  return Array.from(rates, ([model, perMinute]) => ({ model, perMinute })).sort(
    (a, b) => b.perMinute - a.perMinute,
  );
}

/// One model's tokens over all its efforts: fresh, cost-weighted (`weighted`), and its
/// share (0 to 1) of every model's weighted tokens.
export interface ModelShare {
  model: string;
  fresh: number;
  weighted: number;
  share: number;
}

/// One effort's fresh, output, cache-write and cache-read totals within a model.
export interface EffortTotals {
  effort: string | null;
  fresh: number;
  output: number;
  cacheWrite: number;
  cacheRead: number;
}

/// One model with its totals over its efforts, and those efforts in input order.
export interface ModelGroup {
  model: string;
  fresh: number;
  weighted: number;
  cacheRead: number;
  efforts: EffortTotals[];
}

function effortTotals({ effort, total }: ModelUsage): EffortTotals {
  return {
    effort,
    fresh: fresh(total),
    output: total.output,
    cacheWrite: total.cache_write,
    cacheRead: total.cache_read,
  };
}

function emptyGroup(model: string): ModelGroup {
  return { model, fresh: 0, weighted: 0, cacheRead: 0, efforts: [] };
}

/// `models` grouped by model name, ordered by weighted tokens descending then model
/// ascending. Empty when there are no models.
export function modelGroups(models: readonly ModelUsage[]): ModelGroup[] {
  const groups = new Map<string, ModelGroup>();
  const exact = new Map<string, number>();
  for (const usage of models) {
    exact.set(usage.model, (exact.get(usage.model) ?? 0) + weightedTwentieths(usage.total));
    const group = groups.get(usage.model) ?? emptyGroup(usage.model);
    const entry = effortTotals(usage);
    group.fresh += entry.fresh;
    group.weighted += weighted(usage.total);
    group.cacheRead += entry.cacheRead;
    group.efforts.push(entry);
    groups.set(usage.model, group);
  }
  return Array.from(groups.values()).sort(
    (a, b) =>
      (exact.get(b.model) ?? 0) - (exact.get(a.model) ?? 0) ||
      (a.model < b.model ? -1 : a.model > b.model ? 1 : 0),
  );
}

/// Each model's fresh and weighted tokens (efforts summed) and share of the weighted
/// total, in `modelGroups` order. Empty when there are no models or no weighted tokens.
export function modelShares(models: readonly ModelUsage[]): ModelShare[] {
  const groups = modelGroups(models);
  let sum = 0;
  for (const group of groups) sum += group.weighted;
  if (sum === 0) return [];
  return groups.map((group) => ({
    model: group.model,
    fresh: group.fresh,
    weighted: group.weighted,
    share: group.weighted / sum,
  }));
}

/// `shares` (fractions summing to 1) as whole percents that sum to exactly 100, by
/// largest remainder: every share is floored, then the missing points go one each to
/// the largest fractional parts, the earlier position first on a tie. Empty for none.
export function wholePercents(shares: readonly number[]): number[] {
  const exact = shares.map((share) => share * 100);
  const percents = exact.map((value) => Math.floor(value));
  let missing = 100 - percents.reduce((total, percent) => total + percent, 0);
  const byRemainder = exact
    .map((value, index) => ({ index, remainder: value - percents[index] }))
    .sort((a, b) => b.remainder - a.remainder || a.index - b.index);
  for (const { index } of byRemainder) {
    if (missing <= 0) break;
    percents[index] += 1;
    missing -= 1;
  }
  return percents;
}

/// Tokens per minute over a trailing window of `window` buckets: element `i` sums
/// `series[i - window + 1 .. i]` (fewer at the start) and divides by the full window,
/// so a young series ramps up. A running sum keeps it linear. `bucketSecs` is clamped to
/// at least 1 second, so a malformed flow cannot produce Infinity or NaN.
export function rollingRate(series: readonly number[], bucketSecs: number, window = 10): number[] {
  const scale = 60 / (window * Math.max(1, bucketSecs));
  const out: number[] = [];
  let sum = 0;
  for (let i = 0; i < series.length; i++) {
    sum += series[i];
    if (i >= window) sum -= series[i - window];
    out.push(sum * scale);
  }
  return out;
}

/// The running total behind `series`: element `i` is `total` minus the buckets after
/// it, never below 0, so the last element equals `total`.
export function cumulativeSeries(total: number, series: readonly number[]): number[] {
  const out = Array<number>(series.length).fill(0);
  let after = 0;
  for (let i = series.length - 1; i >= 0; i--) {
    out[i] = Math.max(0, total - after);
    after += series[i];
  }
  return out;
}

/// `values` with each gap (`null`) holding the previous value; leading gaps are 0.
export function carryForward(values: ReadonlyArray<number | null>): number[] {
  let last = 0;
  return values.map((value) => {
    if (value !== null) last = value;
    return last;
  });
}

/// How many agents had activity in the trailing `window` buckets, per bucket. Each
/// agent's series is left-padded to `length` first.
export function liveCounts(agents: readonly AgentFlow[], length: number, window = 4): number[] {
  const counts = Array<number>(length).fill(0);
  for (const agent of agents) {
    const series = padLeft(agent.series, length);
    let lastActive = -Infinity;
    for (let i = 0; i < length; i++) {
      if (series[i] > 0) lastActive = i;
      if (i - lastActive < window) counts[i] += 1;
    }
  }
  return counts;
}
