import { TOKEN_KINDS } from "@/components/plan-overview/plan-totals";
import type { StatsView } from "@/lib/statistics/view";
import { modelWithEffort } from "@/lib/format";
import { compactTokens } from "@/lib/tokens";

import { UNIT_HEADS, formatShare, formatValue } from "./format";

function Rows({ view }: { view: StatsView }) {
  const ranked = view.models.toSorted((a, b) => b.value - a.value);
  const top = ranked[0]?.value ?? 0;
  return ranked.map((row) => {
    const unpriced = view.unit === "cost" && view.unpriced.includes(row.model);
    return (
      <tr key={`${row.model}|${row.effort}|${row.lane}`}>
        <td data-label="Model" data-span>
          <i className="st-swatch" style={{ background: row.color }} aria-hidden="true" />{" "}
          {modelWithEffort(row.model, row.effort)}
        </td>
        <td data-label="Lane" className="st-sub">
          {row.lane}
        </td>
        <td data-label={UNIT_HEADS[view.unit]} className="st-num st-strong">
          {unpriced ? "unpriced" : formatValue(view.unit, row.value)}
        </td>
        <td data-label="Share">
          <div className="st-share">
            <div className="st-hbar st-hbar-thin" aria-hidden="true">
              <span
                style={{
                  width: `${top > 0 ? (row.value / top) * 100 : 0}%`,
                  background: row.color,
                }}
              />
            </div>
            <span className="st-sub">{unpriced ? "—" : formatShare(row.share)}</span>
          </div>
        </td>
        <td data-label="Cache hit" className="st-num">
          {formatShare(row.cacheHit)}
        </td>
      </tr>
    );
  });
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

/// The selection by model and effort, and by kind of token.
export function ModelMix({ view }: { view: StatsView }) {
  return (
    <section className="st-card" aria-label="Model mix">
      <h3 className="st-title">Model mix</h3>
      <span className="st-sub">
        Ranked by {view.unitLabel.toLowerCase()}. Effort is the level the agents ran at.
      </span>
      <div className="ledger st-scroll">
        <table className="st-table">
          <thead>
            <tr>
              <th scope="col">Model / effort</th>
              <th scope="col">Lane</th>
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
      <TokenKinds kinds={view.kinds} />
    </section>
  );
}
