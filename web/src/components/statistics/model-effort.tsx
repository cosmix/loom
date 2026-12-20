import type { Lane as ModelLane } from "@/api/schema";
import { TOKEN_KINDS } from "@/components/plan-overview/plan-totals";
import type { EffortTotal } from "@/lib/statistics/effort";
import { plural } from "@/lib/statistics/labels";
import type { Unit } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";
import { compactTokens } from "@/lib/tokens";

import type { AgentKind } from "./agents-math";
import { UNIT_HEADS, formatShare, formatValue } from "./format";
import "./statistics-insights.css";

const LANE_NAMES: Record<ModelLane, string> = { claude: "Claude", codex: "Codex", agy: "Agy" };
/// A lane's bar takes the colour its agents have in the agents chart.
const LANE_KINDS: Record<ModelLane, AgentKind> = { claude: "main", codex: "codex", agy: "agy" };
/// What follows a figure of the measure in a sentence; a cost already carries its unit.
const UNIT_NOUNS: Readonly<Record<Unit, string>> = {
  tokens: " fresh tokens",
  weighted: " weighted units",
  cost: "",
};

/// In the cost measure a model without a rate has a value of 0 that stands for unpriced
/// usage, never for free usage.
function unpricedIn(view: StatsView, model: string): boolean {
  return view.unit === "cost" && view.unpriced.includes(model);
}

/// The effort level as text with a tick whose length follows the level, so the column scans
/// without relying on colour. An effort loom did not record says so and has no tick.
function EffortMark({ effort }: { effort: string | null }) {
  return (
    <span className="st-effort-mark">
      <i className="st-effort-tick" data-effort={effort ?? undefined} aria-hidden="true" />
      {effort ?? <span className="st-sub">not recorded</span>}
    </span>
  );
}

function Rows({ view }: { view: StatsView }) {
  const { rows } = view.effort;
  const top = rows.reduce((most, row) => Math.max(most, row.value), 0);
  return rows.map((row) => {
    const unpriced = unpricedIn(view, row.model);
    return (
      <tr key={`${row.model}|${row.effort}|${row.lane}`}>
        <td data-label="Model" data-span className="st-model-name">
          {row.model}
        </td>
        <td data-label="Effort">
          <EffortMark effort={row.effort} />
        </td>
        <td data-label="Lane" className="st-sub">
          {LANE_NAMES[row.lane]}
        </td>
        <td data-label="Agents" className="st-num">
          {row.agents.toLocaleString("en-US")}
        </td>
        <td data-label={UNIT_HEADS[view.unit]} className="st-num">
          {unpriced ? "unpriced" : formatValue(view.unit, row.value)}
        </td>
        <td data-label="Share">
          <div className="st-share">
            <div className="st-hbar st-hbar-thin" aria-hidden="true">
              <span
                className={`st-kind-${LANE_KINDS[row.lane]}`}
                style={{ width: `${top > 0 ? (row.value / top) * 100 : 0}%` }}
              />
            </div>
            <span className="st-num">{unpriced ? "—" : formatShare(row.share)}</span>
          </div>
        </td>
        <td data-label="Cache hit" className="st-num">
          {formatShare(row.cacheHit)}
        </td>
      </tr>
    );
  });
}

function EffortTable({ view }: { view: StatsView }) {
  return (
    <div className="ledger st-scroll">
      <table className="st-table">
        <thead>
          <tr>
            <th scope="col">Model</th>
            <th scope="col">Effort</th>
            <th scope="col">Lane</th>
            <th scope="col" className="st-num">
              Agents
            </th>
            <th scope="col" className="st-num">
              {UNIT_HEADS[view.unit]}
            </th>
            <th scope="col">Share</th>
            <th scope="col" className="st-num">
              Cache hit
            </th>
          </tr>
        </thead>
        <tbody>
          <Rows view={view} />
        </tbody>
      </table>
    </div>
  );
}

/// One effort level's sum in words. Under cost a model without a rate is left out of the sum
/// and named; a level with no priced model has no sum to show.
function totalText(
  view: StatsView,
  total: EffortTotal,
): { priced: boolean; detail: string; missing: string[] } {
  const models = view.effort.rows.filter((row) => row.effort === total.effort);
  const missing = [
    ...new Set(models.filter((row) => unpricedIn(view, row.model)).map((row) => row.model)),
  ];
  const priced = models.some((row) => !unpricedIn(view, row.model));
  const sum = priced
    ? `${formatValue(view.unit, total.value)}${UNIT_NOUNS[view.unit]}`
    : "unpriced";
  return {
    priced,
    detail: `${sum}, ${plural(total.agents, "agent")}`,
    missing: priced ? missing : [],
  };
}

function ByEffort({ view }: { view: StatsView }) {
  const { byEffort } = view.effort;
  const top = byEffort.reduce((most, total) => Math.max(most, total.value), 0);
  return (
    <div className="st-effort-totals">
      <span className="eyebrow" id="st-by-effort-title">
        By effort, all models
      </span>
      <ul className="st-by-effort" aria-labelledby="st-by-effort-title">
        {byEffort.map((total) => {
          const { priced, detail, missing } = totalText(view, total);
          return (
            <li key={total.effort ?? ""}>
              <div className="st-split">
                <span className="st-strong">
                  <EffortMark effort={total.effort} />
                </span>
                <span className="st-sub">{detail}</span>
              </div>
              <div className="st-share">
                <div className="st-hbar" aria-hidden="true">
                  <span
                    className="st-kind-main"
                    style={{ width: `${top > 0 ? (total.value / top) * 100 : 0}%` }}
                  />
                </div>
                <span className="st-num">{priced ? formatShare(total.share) : "—"}</span>
              </div>
              {missing.length > 0 ? (
                <span className="st-sub">Not in the sum, no rate: {missing.join(", ")}</span>
              ) : null}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function TokenKinds({ kinds }: { kinds: StatsView["kinds"] }) {
  const total = TOKEN_KINDS.reduce((sum, kind) => sum + kinds[kind.key], 0);
  return (
    <div className="st-kinds">
      <span className="eyebrow">Token kinds, all models</span>
      <div className="st-hbar" role="img" aria-label="Token kinds across all models">
        {TOKEN_KINDS.map((kind) =>
          kinds[kind.key] > 0 ? (
            <span
              key={kind.key}
              style={{ width: `${(kinds[kind.key] / total) * 100}%`, background: kind.color }}
            />
          ) : null,
        )}
      </div>
      <ul className="st-legend" aria-label="Token kinds">
        {TOKEN_KINDS.map((kind) => (
          <li key={kind.key}>
            <i className="st-swatch" style={{ background: kind.color }} aria-hidden="true" />
            {kind.label} <span className="st-sub">{compactTokens(kinds[kind.key])}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/// The selection by model and effort level, the same usage summed by effort alone, and by
/// kind of token.
export function ModelEffort({ view }: { view: StatsView }) {
  return (
    <section className="st-card" aria-labelledby="st-effort-title">
      <h3 id="st-effort-title" className="st-title">
        Model and effort
      </h3>
      <p className="st-sub">
        {view.unitLabel} and agents per model at each effort level, largest first.
      </p>
      {view.effort.rows.length === 0 ? (
        <p className="st-empty-line">No tokens in this selection.</p>
      ) : (
        <div className="st-effort">
          <EffortTable view={view} />
          <div className="st-effort-side">
            <ByEffort view={view} />
            <p className="st-sub">
              Effort is recorded per plan and model. Stages do not record it, so agent time by
              effort cannot be shown.
            </p>
            <TokenKinds kinds={view.kinds} />
          </div>
        </div>
      )}
    </section>
  );
}
