import { formatSpan } from "@/components/plan-overview/plan-math";
import type { Phase, StatsView } from "@/lib/statistics/view";

import { formatShare } from "./format";
import { PHASES } from "./phases";

type Secs = Record<Phase, number>;

/// Waiting is shown beside the phases but is not agent time.
function agentSecs(secs: Secs): number {
  return secs.contract + secs.executing + secs.adjudication + secs.retry;
}

/// "integration-verify" as "Integration verify".
function typeLabel(stageType: string): string {
  const words = stageType.replaceAll("-", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function Row({ stageType, secs }: { stageType: string; secs: Secs }) {
  const label = typeLabel(stageType);
  const agent = agentSecs(secs);
  const total = agent + secs.waiting;
  const friction = agent > 0 ? (secs.adjudication + secs.retry) / agent : 0;
  const spoken = PHASES.map((phase) => `${phase.label} ${formatSpan(secs[phase.key])}`);
  return (
    <div className="st-phase-row">
      <div className="st-split">
        <span className="st-strong">{label}</span>
        <span className="st-sub">
          {formatSpan(total)} · {formatShare(friction)} friction
        </span>
      </div>
      <div
        className="st-hbar"
        role="img"
        aria-label={`${label} stage time by phase: ${spoken.join(", ")}`}
      >
        {PHASES.map((phase) =>
          secs[phase.key] > 0 ? (
            <span
              key={phase.key}
              style={{ width: `${(secs[phase.key] / total) * 100}%`, background: phase.color }}
            />
          ) : null,
        )}
      </div>
    </div>
  );
}

/// Where the time of each kind of stage went.
export function PhaseBreakdown({ view }: { view: StatsView }) {
  const totals = view.phaseTotals;
  const agent = agentSecs(totals);
  return (
    <section className="st-card" aria-label="Where stage time goes">
      <h3 className="st-title">Where stage time goes</h3>
      <span className="st-sub">
        Agent time by phase, per kind of stage. Adjudication and retry are time spent re-deciding or
        redoing.
      </span>
      <div className="st-phase-rows">
        {view.phases.map((row) => (
          <Row key={row.stageType} {...row} />
        ))}
      </div>
      <ul className="st-legend" aria-label="Phases">
        {PHASES.map((phase) => (
          <li key={phase.key}>
            <i className="st-swatch" style={{ background: phase.color }} aria-hidden="true" />
            {phase.label}{" "}
            <span className="st-sub">
              {phase.key === "waiting"
                ? `${formatSpan(totals.waiting)}, not agent time`
                : formatShare(agent > 0 ? totals[phase.key] / agent : null)}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
