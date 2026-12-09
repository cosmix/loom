import { useState } from "react";

import { TIGHT_PERCENT } from "@/lib/statistics/quota";
import type { StatsView } from "@/lib/statistics/view";

import { percent, providerName, QuotaChart, readingTime, type Provider } from "./quota-chart";
import "./statistics-quota.css";

type Window = StatsView["window"];

/// The lead figure: what is left of the quota at the reading under the cursor, else at the
/// latest one. A reading past the whole quota leaves nothing. What is left is taken from the
/// rounded used share, so the two figures of the line add up to 100.
function Lead({ series, active }: { series: Provider; active: number | null }) {
  const reading = series.points[active ?? series.points.length - 1];
  const used = percent(reading.usedPercent);
  const when = readingTime(reading);
  return (
    <p className="st-quota-lead">
      <span className="st-quota-now">
        {percent(Math.max(0, 100 - Math.round(reading.usedPercent)))}
      </span>
      <span className="st-quota-left">left of the seven-day quota</span>
      <span className="st-sub">
        {active === null
          ? `${used} used at the latest reading, ${when}`
          : `${used} used at ${when}`}
      </span>
    </p>
  );
}

function QuotaProvider({ series, window }: { series: Provider; window: Window }) {
  const [reading, setActive] = useState<number | null>(null);
  // A narrower window (browser Back) can drop the reading the cursor was on.
  const active = reading !== null && reading < series.points.length ? reading : null;
  const name = providerName(series.provider);
  const readings = series.points.length >= 2;
  return (
    <div className="st-quota">
      <div className="st-quota-head">
        <h4>
          {name} {series.plan !== null && <span className="st-sub">{series.plan}</span>}
        </h4>
        {readings && (
          <dl className="st-quota-figures">
            <div>
              <dt>Median peak before reset</dt>
              <dd>{percent(series.medianPeak)}</dd>
            </div>
            <div>
              <dt>Windows at {TIGHT_PERCENT}% or above</dt>
              <dd>{series.tightWindows}</dd>
            </div>
          </dl>
        )}
      </div>
      {readings ? (
        <>
          <Lead series={series} active={active} />
          <QuotaChart series={series} window={window} active={active} setActive={setActive} />
        </>
      ) : (
        <p className="st-empty-line">Fewer than two {name} readings in the selected dates.</p>
      )}
    </div>
  );
}

export function QuotaHeadroom({ view }: { view: StatsView }) {
  return (
    <section className="st-card" aria-labelledby="st-quota-title">
      <h3 id="st-quota-title" className="st-title">
        Subscription headroom
      </h3>
      <p className="st-sub">
        Seven-day quota used over the selected dates. The weekday, hour and project selection does
        not apply.
      </p>
      {view.quota.length === 0 ? (
        <p className="st-empty-line st-quota-none">No quota readings in the selected dates.</p>
      ) : (
        <div className="st-quotas">
          {view.quota.map((series) => (
            <QuotaProvider key={series.provider} series={series} window={view.window} />
          ))}
        </div>
      )}
    </section>
  );
}
