import "./statistics-insights.css";

export interface Figure {
  label: string;
  value: string;
  /// What the figure counts, under it.
  detail: string;
}

interface Props {
  /// Names the group for a screen reader.
  label: string;
  items: readonly Figure[];
  /// Ruled into one box like the page's totals; plain otherwise.
  boxed?: boolean;
}

/// A section's lead figures: a label, the figure and what it counts.
export function Figures({ label, items, boxed = false }: Props) {
  return (
    <div className={boxed ? "st-kpis st-figs-boxed" : "st-figs"} role="group" aria-label={label}>
      {items.map((item) => (
        <div key={item.label} className={boxed ? "st-kpi" : "st-fig"}>
          <span className="st-kpi-label">{item.label}</span>
          <span className="st-kpi-value">{item.value}</span>
          <span className="st-sub">{item.detail}</span>
        </div>
      ))}
    </div>
  );
}
