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
}

/// A section's lead figures: a label, the figure and what it counts. They sit plain on the
/// card; only the page's totals are ruled into a box.
export function Figures({ label, items }: Props) {
  return (
    <div className="st-figs" role="group" aria-label={label}>
      {items.map((item) => (
        <div key={item.label} className="st-fig">
          <span className="st-kpi-label">{item.label}</span>
          <span className="st-kpi-value">{item.value}</span>
          <span className="st-sub">{item.detail}</span>
        </div>
      ))}
    </div>
  );
}
