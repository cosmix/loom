import type { StatsView } from "@/lib/statistics/view";

/// Up to three sentences computed from the selection; nothing when there is nothing to say.
export function Findings({ view }: { view: StatsView }) {
  if (view.findings.length === 0) return null;
  return (
    <ul className="st-findings" aria-label="Findings">
      {view.findings.slice(0, 3).map((finding) => (
        <li key={finding.tag} className="st-finding">
          <span className="eyebrow">{finding.tag}</span>
          <span className="st-finding-text">
            <b>{finding.lead}</b> {finding.rest}
          </span>
        </li>
      ))}
    </ul>
  );
}
