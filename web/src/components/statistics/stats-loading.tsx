import { useId, type CSSProperties } from "react";

import "./statistics.css";
import "./stats-loading.css";

const WARP_XS = Array.from({ length: 15 }, (_, index) => 28 + index * 16);
const CROSSING_XS = [80, 140, 200] as const;
const END_XS = [20, 260] as const;

const SOURCES: readonly { label: string; delay: string }[] = [
  { label: "Plans archive", delay: "0s" },
  { label: "Quota history", delay: "1.6s" },
  { label: "Planner upkeep", delay: "3.2s" },
];

const KPI_GHOSTS: readonly [string, string, string][] = [
  ["54%", "38%", "74%"],
  ["46%", "52%", "80%"],
  ["60%", "44%", "70%"],
  ["66%", "40%", "76%"],
  ["44%", "48%", "82%"],
  ["50%", "38%", "84%"],
];

const CHART_BAR_HEIGHTS = [
  24, 38, 30, 52, 66, 44, 72, 58, 84, 62, 76, 48, 68, 90, 64, 52, 74, 42, 56, 32,
] as const;

function cssVars(vars: Record<string, string | number>): CSSProperties {
  return vars as CSSProperties;
}

function LoomWeaveGraphic() {
  const uid = useId();
  const clipId = `st-weave-clip-${uid}`;

  return (
    <svg className="st-loading-art" viewBox="0 0 280 76" aria-hidden="true" focusable="false">
      <defs>
        <clipPath id={clipId}>
          <rect x="20" y="14" width="240" height="48" />
        </clipPath>
      </defs>

      {/* Loom beams and end-caps. */}
      <g className="st-weave-frame">
        <line x1="14" y1="14" x2="266" y2="14" />
        <line x1="14" y1="62" x2="266" y2="62" />
        <line x1="14" y1="12" x2="14" y2="16" />
        <line x1="266" y1="12" x2="266" y2="16" />
        <line x1="14" y1="60" x2="14" y2="64" />
        <line x1="266" y1="60" x2="266" y2="64" />
      </g>

      {/* 15 fine vertical warp hairlines extending slightly past each beam. */}
      <g className="st-weave-warp">
        {WARP_XS.map((x) => (
          <line key={x} x1={x} y1="11" x2={x} y2="65" />
        ))}
      </g>

      {/* Symmetrically interlaced primary accent weft and monochrome counter-weft. */}
      <g clipPath={`url(#${clipId})`}>
        <path className="st-weave-rail" d="M 20 38 Q 50 14, 80 38 T 140 38 T 200 38 T 260 38" />
        <path
          className="st-weave-rail st-weave-rail-counter"
          d="M 20 38 Q 50 58, 80 38 T 140 38 T 200 38 T 260 38"
        />
        <path
          className="st-weave-shuttle st-weave-shuttle-counter"
          d="M 20 38 Q 50 58, 80 38 T 140 38 T 200 38 T 260 38"
          pathLength={100}
        />
        <path
          className="st-weave-shuttle st-weave-shuttle-primary"
          d="M 20 38 Q 50 14, 80 38 T 140 38 T 200 38 T 260 38"
          pathLength={100}
        />
      </g>

      {/* Precision monochrome eyelets at end anchors and crossings. */}
      <g className="st-weave-eyelets">
        {CROSSING_XS.map((x) => (
          <circle key={x} cx={x} cy="38" r="1.3" />
        ))}
        {END_XS.map((x) => (
          <circle key={x} cx={x} cy="38" r="2" />
        ))}
      </g>
    </svg>
  );
}

function KpiGhostBand() {
  return (
    <div className="st-kpis st-loading-kpis">
      {KPI_GHOSTS.map(([labelW, valueW, subW], index) => (
        <div
          key={index}
          className="st-kpi"
          style={cssVars({ "--st-shimmer-delay": `${index * 110}ms` })}
        >
          <span className="st-shimmer st-shimmer-label" style={{ width: labelW }} />
          <span className="st-shimmer st-shimmer-value" style={{ width: valueW }} />
          <span className="st-shimmer st-shimmer-sub" style={{ width: subW }} />
        </div>
      ))}
    </div>
  );
}

function ChartGhostCard() {
  return (
    <div className="st-card st-loading-chart">
      <div className="st-loading-chart-head">
        <span className="st-shimmer st-shimmer-title" style={{ width: "22%" }} />
        <span className="st-shimmer st-shimmer-sub" style={{ width: "36%" }} />
      </div>
      <div className="st-loading-bars">
        <span className="st-loading-gridline" style={{ bottom: "33%" }} />
        <span className="st-loading-gridline" style={{ bottom: "66%" }} />
        {CHART_BAR_HEIGHTS.map((height, index) => (
          <span
            key={index}
            className="st-loading-bar"
            style={{
              height: `${height}%`,
              ...cssVars({ "--bar-i": index }),
            }}
          />
        ))}
      </div>
    </div>
  );
}

export function StatsLoading() {
  return (
    <div className="st-loading-shell" aria-busy="true">
      <section className="st-card st-loading-hero" aria-label="Loading statistics">
        <LoomWeaveGraphic />
        <div className="st-loading-copy">
          <span className="eyebrow">All projects on this machine</span>
          <p className="st-loading-status" role="status">
            Reading the archive.
          </p>
        </div>
        <ul className="st-loading-sources" aria-hidden="true">
          {SOURCES.map((source) => (
            <li
              key={source.label}
              className="st-loading-source"
              style={cssVars({ "--st-delay": source.delay })}
            >
              {source.label}
            </li>
          ))}
        </ul>
      </section>

      <div className="st-loading-preview" aria-hidden="true">
        <KpiGhostBand />
        <ChartGhostCard />
      </div>
    </div>
  );
}
