import { formatSpan } from "@/components/plan-overview/plan-math";
import { plural } from "@/lib/statistics/labels";
import type { PlanShape as Shape } from "@/lib/statistics/shape";
import type { StatsView } from "@/lib/statistics/view";
import { compactTokens } from "@/lib/tokens";

import { Figures, type Figure } from "./figures";
import { ShapePlot } from "./shape-plot";
import "./statistics-insights.css";

/// A median of whole numbers is whole or ends in a half.
const countText = (value: number) => (Number.isInteger(value) ? String(value) : value.toFixed(1));
const timesText = (value: number) => `${value.toFixed(1)}×`;

/// The four figures. With one plan a median is that plan's own figure, so the details name
/// the plan instead of a spread.
function figures({ rows, median, max }: Shape): Figure[] {
  const one = rows.length === 1;
  const stages = rows.reduce((sum, row) => sum + row.stages, 0);
  const timed = max.wallSecs > 0;
  return [
    {
      label: "Stages per plan",
      value: countText(median.stages),
      detail: one ? "in the one plan here" : `median, the largest has ${max.stages}`,
    },
    {
      label: "Wall time",
      value: formatSpan(median.wallSecs),
      detail: one ? "from start to finish" : `median, the longest ran ${formatSpan(max.wallSecs)}`,
    },
    {
      label: "Parallel gain",
      value: timed ? timesText(median.gain) : "—",
      detail: !timed
        ? "no plan here has a wall time"
        : one
          ? "execution over wall time"
          : `median execution over wall time, highest ${timesText(max.gain)}`,
    },
    {
      label: "Fresh tokens per stage",
      value: compactTokens(median.freshPerStage),
      detail: one
        ? `over ${plural(stages, "stage")}`
        : `median plan, ${plural(stages, "stage")} in all`,
    },
  ];
}

/// How the selected plans are built: how many stages, how long they ran and how far their
/// stages overlapped, as four figures and one dot per plan.
export function PlanShape({ view }: { view: StatsView }) {
  const { shape } = view;
  return (
    <section className="st-card" aria-labelledby="st-shape-title">
      <h3 id="st-shape-title" className="st-title">
        Plan shape
      </h3>
      <p className="st-sub">
        How long plans run and how much of the work overlaps. Each plan counts whole, whatever part
        of it the selection covers.
      </p>
      {shape.rows.length === 0 ? (
        <p className="st-empty-line">No plans in this selection.</p>
      ) : (
        <div className="st-shape">
          <Figures label="Plan shape" items={figures(shape)} boxed />
          <ShapePlot shape={shape} />
        </div>
      )}
    </section>
  );
}
