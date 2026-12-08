import { ChevronRight } from "lucide-react";
import { useId } from "react";

import type { AgentFlow, CodexJob } from "@/api/schema";
import { useNow } from "@/components/hooks/use-now";
import { HeatStrip } from "@/components/sparkline";
import { toneClass } from "@/components/state-badge";
import { useDisclosure } from "@/components/use-disclosure";
import { jobStatus, jobTimingText } from "@/lib/codex-jobs";
import { modelWithEffort } from "@/lib/format";
import { agentLabel, compactTokens, fresh, isCodexLane, type Team } from "@/lib/tokens";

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

/// A codex job's outcome chip (its reason on hover) and how long it ran against
/// its deadline. A running job's clock ticks; a finished one is fixed.
function CodexJobMeta({ job }: { job: CodexJob }) {
  const now = useNow();
  const status = jobStatus(job, now);
  return (
    <span data-testid="codex-job-meta" className="flex items-baseline gap-1.5 text-[11px]">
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
      className="shrink-0 whitespace-nowrap text-[11px] text-muted-foreground"
    >
      {`team of ${team.members}`}
    </span>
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
  const state = live ? "live" : "idle";
  return (
    <div className="flex min-w-0 flex-col">
      <span className="flex items-center gap-1.5 text-sm font-medium">
        <span
          role="img"
          aria-label={state}
          data-testid="agent-dot"
          data-state={state}
          className={`size-2 shrink-0 rounded-full bg-(--tone) ${live ? "tone-completed dot-live" : "tone-dimmed"}`}
        />
        <span className="min-w-0 wrap-anywhere" title={label}>
          {label}
        </span>
        {isCodexLane(agent) && <span className={`${CHIP} text-muted-foreground`}>codex</span>}
        {team && <TeamNote team={team} />}
      </span>
      {parentLabel && (
        <span data-testid="lane-parent" className="text-[11px] text-muted-foreground wrap-anywhere">
          {`spawned by ${parentLabel}`}
        </span>
      )}
      {/* Below `sm` the model and id stack: side by side, the id is left no width. */}
      <span className="flex min-w-0 items-baseline font-mono text-[11px] text-muted-foreground max-sm:flex-col max-sm:items-start">
        <span className="shrink-0">
          {modelWithEffort(agent.model ?? "unknown model", agent.effort)}
        </span>
        <span className="shrink-0 whitespace-pre max-sm:hidden"> · </span>
        <span className="min-w-0 wrap-anywhere" title={agent.id}>
          {agent.id}
        </span>
      </span>
      {job && <CodexJobMeta job={job} />}
    </div>
  );
}

/// The mark of a lane another agent spawned: indented under it on a hairline.
/// From `md` up its identity track gives back the indent (`ml-2`, the 1px rule,
/// `pl-3`), so its strip's cells stay in line with every other lane's.
const MEMBER =
  "ml-2 border-l border-hairline pl-3 md:grid-cols-[minmax(0,calc(20rem-1.25rem-1px))_minmax(0,1fr)_auto_auto]";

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
      className={`grid grid-cols-[minmax(0,20rem)_minmax(0,1fr)_auto_auto] items-center gap-x-3 gap-y-1 max-md:grid-cols-[minmax(0,1fr)_auto_auto] ${parent === null ? "" : MEMBER}`}
    >
      <LaneIdentity agent={agent} job={job} team={team} parentLabel={parentLabel} />
      <HeatStrip
        values={series}
        max={max}
        label={`${agentLabel(agent)} fresh tokens per 30 s, ${window}`}
        className="max-md:order-last max-md:col-span-3"
      />
      <span className="w-16 text-right font-mono text-xs tabular-nums text-muted-foreground">
        {agent.active ? `${compactTokens(fresh(agent.rate))}/m` : "—"}
      </span>
      <span className="w-16 text-right font-mono text-xs tabular-nums">
        {compactTokens(fresh(agent.total))}
      </span>
    </li>
  );
}

/// A native codex job with no lane: it failed before a Codex thread started, so it has
/// no token agent. The row shows who it was and how it ended, with no strip and no tokens.
function UnthreadedJob({ job }: { job: CodexJob }) {
  return (
    <li
      data-testid="codex-job-row"
      className="grid grid-cols-[minmax(0,20rem)_minmax(0,1fr)_auto_auto] items-center gap-x-3 gap-y-1 max-md:grid-cols-[minmax(0,1fr)_auto_auto]"
    >
      <div className="flex min-w-0 flex-col">
        <span className="flex items-center gap-1.5 text-sm font-medium">
          <span className="min-w-0 wrap-anywhere">{job.unit_id}</span>
          <span className={`${CHIP} text-muted-foreground`}>codex</span>
        </span>
        <span className="font-mono text-[11px] text-muted-foreground wrap-anywhere">
          {modelWithEffort(job.model, job.effort)} · no thread
        </span>
        <CodexJobMeta job={job} />
      </div>
      <span aria-hidden="true" className="max-md:hidden" />
      <span className="w-16 text-right font-mono text-xs tabular-nums text-muted-foreground">
        —
      </span>
      <span className="w-16 text-right font-mono text-xs tabular-nums">—</span>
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
        <ul id={panel} className="mt-2 flex flex-col gap-2 border-l border-hairline pl-3">
          {rows.map(({ agent, job }) => (
            <li
              key={agent.id}
              data-testid="earlier-agent"
              data-agent-id={agent.id}
              className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3"
            >
              <LaneIdentity agent={agent} job={job} />
              <span className="w-16 text-right font-mono text-xs tabular-nums">
                {compactTokens(fresh(agent.total))}
              </span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/// The lanes active in the window (and the agents that spawned them), followed by
/// unthreaded jobs and the earlier-agents fold. Rows keep their incoming order.
export function TokenLanes({
  rows,
  unthreaded,
  max,
  window,
}: {
  rows: LaneRow[];
  unthreaded: CodexJob[];
  max: number;
  window: string;
}) {
  const ancestors = liveAncestors(rows);
  const shown = (row: LaneRow) => !isIdleRow(row) || ancestors.has(row.agent.id);
  const earlier = rows.filter((row) => !shown(row));
  return (
    <ul className="flex flex-col gap-2.5">
      {rows.filter(shown).map((row) => (
        <Lane key={row.agent.id} {...row} max={max} window={window} />
      ))}
      {unthreaded.map((job) => (
        <UnthreadedJob key={job.invocation_id} job={job} />
      ))}
      {earlier.length > 0 && <EarlierAgents rows={earlier} />}
    </ul>
  );
}
