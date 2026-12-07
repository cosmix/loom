import type { StatsView } from "@/lib/statistics/view";
import { compactTokens, maxOf } from "@/lib/tokens";

import { formatShare } from "./format";
import "./statistics-lower.css";

type Row = StatsView["upkeep"][number];

const TRIGGERS = [
  { key: "background", label: "Background", color: "var(--tone-dimmed)" },
  { key: "button", label: "Button", color: "var(--tone-executing)" },
  { key: "refinement", label: "Refinement", color: "var(--tone-contract)" },
] as const;

function ProjectRow({ row, largest }: { row: Row; largest: number }) {
  const text = TRIGGERS.map(
    ({ key, label }) => `${label.toLowerCase()} ${compactTokens(row.byTrigger[key])}`,
  ).join(", ");
  return (
    <li>
      <span className="st-upkeep-name">{row.project}</span>
      <div
        className="st-hbar st-upkeep-bar"
        role="img"
        aria-label={`${row.project} summary rebuild tokens by trigger: ${text}`}
        title={text}
      >
        {TRIGGERS.map(({ key, color }) => (
          <span
            key={key}
            style={{
              width: `${largest > 0 ? (row.byTrigger[key] / largest) * 100 : 0}%`,
              background: color,
            }}
          />
        ))}
      </div>
      <span className="st-upkeep-total">{compactTokens(row.total)}</span>
    </li>
  );
}

function Legend({ rows }: { rows: readonly Row[] }) {
  const all = rows.reduce((sum, row) => sum + row.total, 0);
  return (
    <ul className="st-legend" aria-label="Rebuild triggers">
      {TRIGGERS.map(({ key, label, color }) => {
        const spent = rows.reduce((sum, row) => sum + row.byTrigger[key], 0);
        return (
          <li key={key}>
            <i className="st-swatch" style={{ background: color }} aria-hidden="true" />
            {label} <span className="st-sub">{formatShare(all > 0 ? spent / all : null)}</span>
          </li>
        );
      })}
    </ul>
  );
}

export function Upkeep({ view }: { view: StatsView }) {
  const largest = maxOf(view.upkeep.map((row) => row.total));
  return (
    <section className="st-card" aria-labelledby="st-upkeep-title">
      <h3 id="st-upkeep-title" className="st-title">
        Planner upkeep
      </h3>
      <p className="st-sub">
        Tokens the planner spent rebuilding document summaries in the selection, by what triggered
        the rebuild.
      </p>
      {view.upkeep.length === 0 ? (
        <p className="st-empty-line">No summary rebuilds in the selection.</p>
      ) : (
        <>
          <ul className="st-upkeep">
            {view.upkeep.map((row) => (
              <ProjectRow key={row.project} row={row} largest={largest} />
            ))}
          </ul>
          <Legend rows={view.upkeep} />
        </>
      )}
    </section>
  );
}
