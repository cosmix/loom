import { ChevronRight } from "lucide-react";
import { type ReactNode, useId } from "react";

import type { AgentFlow, CodexJob } from "@/api/schema";
import { useNow } from "@/components/hooks/use-now";
import { ProviderMark } from "@/components/provider-mark";
import { HeatStrip } from "@/components/sparkline";
import { toneClass } from "@/components/state-badge";
import { useDisclosure } from "@/components/use-disclosure";
import { jobStatus, jobTimingText } from "@/lib/codex-jobs";
import { modelWithEffort } from "@/lib/format";
import {
  agentLabel,
  compactTokens,
  fresh,
  laneProvider,
  type Provider,
  type Team,
} from "@/lib/tokens";

import "./stage-token-lanes.css";

interface LaneRow {
  agent: AgentFlow;
  series: number[];
  /// The native worker invocation behind a codex lane, when the stage reports one.
  job?: CodexJob;
  /// The id of the agent that spawned this one, when that agent has a row here.
  parent: string | null;
  /// The label of that parent, shown on the lane so the link is read, not only drawn.
  parentLabel?: string;
  /// The members this agent spawned; absent when it spawned none.
  team?: Team;
}

const CHIP = "rounded-sm border border-hairline px-1 text-[10px]";
/// A line under the label, starting on the label's x. Below `sm` it starts under the
/// mark instead: the identity track is too narrow there to give the mark's slot away.
const DETAIL = "col-start-2 min-w-0 max-sm:col-span-full";

/// A codex job's outcome chip (its reason on hover) and how long it ran against
/// its deadline. A running job's clock ticks; a finished one is fixed.
function CodexJobMeta({ job }: { job: CodexJob }) {
  const now = useNow();
  const status = jobStatus(job, now);
  return (
    <span
      data-testid="codex-job-meta"
      className={`${DETAIL} mt-0.5 flex items-baseline gap-1.5 text-[11px]`}
    >
      <span title={status.reason} className={`${CHIP} ${toneClass(status.tone)}`}>
        {status.text}
      </span>
      <span className="font-mono tabular-nums text-muted-foreground">
        {jobTimingText(job, now)}
      </span>
    </span>
  );
}

/// True when the agent drew nothing in the visible window. Such a row is folded
/// unless a row below it in the spawn tree drew something.
function isIdleRow({ series }: LaneRow): boolean {
  return series.every((value) => value === 0);
}

/// The ids of every agent above a row that is not idle. Walks `parent` links
/// upward; an id already collected ends the walk, so a loop cannot hang it.
function liveAncestors(rows: readonly LaneRow[]): Set<string> {
  const parents = new Map(rows.map((row) => [row.agent.id, row.parent]));
  const ancestors = new Set<string>();
  for (const row of rows) {
    if (isIdleRow(row)) continue;
    let id = row.parent;
    while (id !== null && !ancestors.has(id)) {
      ancestors.add(id);
      id = parents.get(id) ?? null;
    }
  }
  return ancestors;
}

function TeamNote({ team }: { team: Team }) {
  return (
    <span
      data-testid="lane-team"
      title={`${compactTokens(team.fresh)} fresh tokens in the team`}
      className="ml-0.5 whitespace-nowrap text-[11px] text-muted-foreground"
    >
      {`team of ${team.members}`}
    </span>
  );
}

/// A row's vendor mark with its live-state dot seated on the lower right corner,
/// then the row's lines: the label beside the mark, each `DETAIL` line under the label.
function Identity({
  provider,
  live,
  children,
}: {
  provider: Provider;
  live: boolean;
  children: ReactNode;
}) {
  const state = live ? "live" : "idle";
  return (
    <div className="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-start gap-x-2.5">
      <span className="relative mt-0.5">
        <ProviderMark
          provider={provider}
          className={live ? "text-foreground" : "text-muted-foreground"}
        />
        <span
          role="img"
          aria-label={state}
          data-testid="agent-dot"
          data-state={state}
          className={`absolute -right-1 -bottom-1 size-2 rounded-full bg-(--tone) outline-2 outline-(color:--lane-surface) ${live ? "tone-completed dot-live" : "tone-dimmed"}`}
        />
      </span>
      {children}
    </div>
  );
}

/// The label line is inline flow, so a chip follows the last word of a label that wraps.
const TITLE = "text-sm font-medium wrap-anywhere";
/// The provider chip after the label of a native worker's lane or job row.
function WorkerChip({ name }: { name: "codex" | "agy" }) {
  return (
    <>
      {" "}
      <span className={`${CHIP} ml-0.5 inline-block text-muted-foreground`}>{name}</span>
    </>
  );
}

function LaneIdentity({
  agent,
  job,
  team,
  parentLabel,
}: {
  agent: AgentFlow;
  job?: CodexJob;
  team?: Team;
  parentLabel?: string;
}) {
  const label = agentLabel(agent);
  // A finished job is never live, even while its transcript still reads as active.
  const live = agent.active && job?.phase !== "terminal";
  return (
    <Identity provider={laneProvider(agent)} live={live}>
      <span className={TITLE}>
        <span title={label}>{label}</span>
        {(agent.kind === "codex" || agent.kind === "agy") && <WorkerChip name={agent.kind} />}
        {team && " "}
        {team && <TeamNote team={team} />}
      </span>
      {parentLabel && (
        <span
          data-testid="lane-parent"
          className={`${DETAIL} text-[11px] text-muted-foreground wrap-anywhere`}
        >
          {`spawned by ${parentLabel}`}
        </span>
      )}
      {/* Below `sm` the model and id stack: side by side, the id is left no width. */}
      <span
        className={`${DETAIL} flex items-baseline font-mono text-[11px] text-muted-foreground max-sm:flex-col max-sm:items-start`}
      >
        <span className="shrink-0">
          {modelWithEffort(agent.model ?? "unknown model", agent.effort)}
        </span>
        <span className="shrink-0 whitespace-pre max-sm:hidden"> · </span>
        <span className="max-w-full min-w-0 truncate" title={agent.id}>
          {agent.id}
        </span>
      </span>
      {job && <CodexJobMeta job={job} />}
    </Identity>
  );
}

/// The mark of a lane another agent spawned: indented under it on a hairline.
/// From `md` up its identity track gives back the indent (`ml-2`, the 1px rule,
/// `pl-3`), so its strip's cells stay in line with every other lane's.
/// `--lane-indent` is how far its padding box sits from the list's left edge
/// (`ml-2` and the rule), which a codex well reaches back across.
const MEMBER =
  "ml-2 border-l border-hairline pl-3 [--lane-indent:calc(0.5rem+1px)] md:grid-cols-[minmax(0,calc(20rem-1.25rem-1px))_minmax(0,1fr)_auto_auto]";

const ROW =
  "grid grid-cols-[minmax(0,20rem)_minmax(0,1fr)_auto_auto] items-center gap-x-3 gap-y-1 max-md:grid-cols-[minmax(0,1fr)_auto_auto]";
const FIGURE = "w-16 text-right font-mono text-xs tabular-nums";

function Lane({
  agent,
  series,
  job,
  parent,
  parentLabel,
  team,
  max,
  window,
}: LaneRow & {
  max: number;
  /// The span the strip covers, as in "last 60 min".
  window: string;
}) {
  return (
    <li
      data-testid="token-lane"
      data-agent-id={agent.id}
      data-parent={parent ?? undefined}
      data-provider={laneProvider(agent)}
      className={`${ROW} ${parent === null ? "" : MEMBER}`}
    >
      <LaneIdentity agent={agent} job={job} team={team} parentLabel={parentLabel} />
      <HeatStrip
        values={series}
        max={max}
        label={`${agentLabel(agent)} fresh tokens per 30 s, ${window}`}
        className="max-md:order-last max-md:col-span-3"
      />
      <span className={`${FIGURE} text-muted-foreground`}>
        {agent.active ? `${compactTokens(fresh(agent.rate))}/m` : "—"}
      </span>
      <span className={FIGURE}>{compactTokens(fresh(agent.total))}</span>
    </li>
  );
}

/// What a job row says about the session behind it, by provider: Codex reads thread and
/// rollout, agy reads session and usage.
const JOB_WORDING = {
  codex: { provider: "openai", none: "no thread", pending: "awaiting rollout" },
  agy: { provider: "agy", none: "no session", pending: "awaiting usage" },
} as const;

/// A native worker job with no lane: either no session started (`thread_id` is null), or
/// one did and its usage is not found yet, so no token agent carries it. The row shows who
/// it was and how it stands, with no strip and no tokens.
function UnmatchedJob({ job }: { job: CodexJob }) {
  const wording = JOB_WORDING[job.provider];
  return (
    <li data-testid="codex-job-row" data-provider={wording.provider} className={ROW}>
      <Identity provider={wording.provider} live={false}>
        <span className={TITLE}>
          <span title={job.unit_id}>{job.unit_id}</span>
          <WorkerChip name={job.provider} />
        </span>
        <span className={`${DETAIL} font-mono text-[11px] text-muted-foreground wrap-anywhere`}>
          {modelWithEffort(job.model, job.effort)} ·{" "}
          {job.thread_id === null ? wording.none : wording.pending}
        </span>
        <CodexJobMeta job={job} />
      </Identity>
      <span aria-hidden="true" className="max-md:hidden" />
      <span className={`${FIGURE} text-muted-foreground`}>—</span>
      <span className={FIGURE}>—</span>
    </li>
  );
}

/// Agents with nothing in the window, folded into one row under the lanes so a
/// blank strip never reads as broken. Opens to each one's identity and fresh
/// total; no heat strip. A lead with a visible member is not folded.
function EarlierAgents({ rows }: { rows: LaneRow[] }) {
  const [open, toggle] = useDisclosure(false);
  const panel = useId();
  const total = rows.reduce((sum, { agent }) => sum + fresh(agent.total), 0);
  return (
    <li data-testid="earlier-agents" className="list-none">
      <button
        type="button"
        className="disclosure-toggle w-full text-[11px] text-muted-foreground"
        aria-expanded={open}
        aria-controls={open ? panel : undefined}
        onClick={toggle}
      >
        <ChevronRight aria-hidden="true" className="disclosure-chevron" />
        <span>{rows.length === 1 ? "1 earlier agent" : `${rows.length} earlier agents`}</span>
        <span className="ml-auto font-mono text-xs tabular-nums text-foreground">
          {compactTokens(total)}
        </span>
      </button>
      {open && (
        <ul
          id={panel}
          className="mt-2.5 flex flex-col gap-(--lane-gap) border-l border-hairline pl-3 [--lane-indent:calc(0.75rem+1px)]"
        >
          {rows.map(({ agent, job }) => (
            <li
              key={agent.id}
              data-testid="earlier-agent"
              data-agent-id={agent.id}
              data-provider={laneProvider(agent)}
              className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3"
            >
              <LaneIdentity agent={agent} job={job} />
              <span className={FIGURE}>{compactTokens(fresh(agent.total))}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/// The lanes active in the window (and the agents that spawned them), followed by
/// unmatched jobs and the earlier-agents fold. Rows keep their incoming order.
export function TokenLanes({
  rows,
  unmatched,
  max,
  window,
}: {
  rows: LaneRow[];
  unmatched: CodexJob[];
  max: number;
  window: string;
}) {
  const ancestors = liveAncestors(rows);
  const shown = (row: LaneRow) => !isIdleRow(row) || ancestors.has(row.agent.id);
  const earlier = rows.filter((row) => !shown(row));
  return (
    <ul className="token-lanes flex flex-col gap-(--lane-gap)">
      {rows.filter(shown).map((row) => (
        <Lane key={row.agent.id} {...row} max={max} window={window} />
      ))}
      {unmatched.map((job) => (
        <UnmatchedJob key={job.invocation_id} job={job} />
      ))}
      {earlier.length > 0 && <EarlierAgents rows={earlier} />}
    </ul>
  );
}
