import { useAtomValue } from "jotai/react";
import { useMemo, useState } from "react";
import { useSearchParams } from "react-router";

import { createStatisticsClient, type StatisticsClient } from "@/api/statistics";
import { clockHm } from "@/components/plan-overview/plan-math";
import { ActivityHeat } from "@/components/statistics/activity-heat";
import { Controls } from "@/components/statistics/controls";
import { CoverageNotes } from "@/components/statistics/coverage-notes";
import { DayTable } from "@/components/statistics/day-table";
import { Findings } from "@/components/statistics/findings";
import { KpiBand } from "@/components/statistics/kpi-band";
import { MetricStrip } from "@/components/statistics/metric-strip";
import { ModelMix } from "@/components/statistics/model-mix";
import { PhaseBreakdown } from "@/components/statistics/phase-breakdown";
import { PlansTable } from "@/components/statistics/plans-table";
import { QuotaHeadroom } from "@/components/statistics/quota-headroom";
import { RateCardPanel } from "@/components/statistics/rate-card";
import {
  SkippedNotice,
  StatsEmpty,
  StatsError,
  StatsLoading,
} from "@/components/statistics/states";
import { TimeSelection } from "@/components/statistics/time-selection";
import { Upkeep } from "@/components/statistics/upkeep";
import { UsageChart } from "@/components/statistics/usage-chart";
import { useStatistics } from "@/components/statistics/use-statistics";
import { dayLabel, plural } from "@/lib/statistics/labels";
import { parseParams, writeParams, type StatsParams } from "@/lib/statistics/params";
import { rateCardAtom } from "@/lib/statistics/rates";
import { buildView, type StatsView } from "@/lib/statistics/view";

import "@/components/statistics/statistics.css";

const defaultClient = createStatisticsClient();

/// The selection as the URL holds it. Opening a plan's breakdown pushes a history entry,
/// so Back closes it; every other change replaces the current one.
function useParams(): [StatsParams, (next: StatsParams) => void] {
  const [search, setSearch] = useSearchParams();
  const params = useMemo(() => parseParams(search), [search]);
  const onParams = (next: StatsParams) => {
    const opening = params.plan === null && next.plan !== null;
    setSearch(writeParams(next, search), { replace: !opening });
  };
  return [params, onParams];
}

interface HeadProps {
  view: StatsView;
  /// The plan sections are shown, so the controls over them are too.
  selectable: boolean;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
  ratesOpen: boolean;
  onToggleRates: () => void;
  readAt: Date | null;
  reading: boolean;
  failed: boolean;
  onRefresh: () => void;
}

function coverageText(view: StatsView): string {
  const { plans, activeHours, firstActive } = view.coverage;
  const counted = `${plural(plans, "plan")} active across ${plural(activeHours, "hour")} in this selection`;
  return firstActive === null ? counted : `${counted} · archive starts ${dayLabel(firstActive)}`;
}

function resetSelection(params: StatsParams): StatsParams {
  return {
    ...params,
    range: 30,
    from: null,
    to: null,
    bucket: "day",
    weekdays: [],
    hours: [],
    projects: [],
    lane: "all",
  };
}

function SelectionActions({ params, onParams, ratesOpen, onToggleRates }: HeadProps) {
  return (
    <>
      <button type="button" className="st-btn" onClick={() => onParams(resetSelection(params))}>
        Reset selection
      </button>
      <button
        type="button"
        className="st-btn"
        aria-pressed={params.compare}
        onClick={() => onParams({ ...params, compare: !params.compare })}
      >
        {params.compare ? "Comparing with the period before" : "Compare with the period before"}
      </button>
      <button type="button" className="st-btn" aria-expanded={ratesOpen} onClick={onToggleRates}>
        Rate card
      </button>
    </>
  );
}

function PageHead(props: HeadProps) {
  const { view, selectable, readAt, reading, failed, onRefresh } = props;
  return (
    <div className="st-head">
      <div className="st-head-text">
        <span className="eyebrow">All projects on this machine</span>
        <h2 className="st-heading">Statistics</h2>
        <span className="st-sub">{coverageText(view)}</span>
      </div>
      <div className="st-actions">
        {selectable ? <SelectionActions {...props} /> : null}
        <button type="button" className="st-btn" aria-busy={reading} onClick={onRefresh}>
          Refresh
        </button>
        {readAt ? <span className="st-sub">read at {clockHm(readAt)}</span> : null}
        {failed ? (
          <span className="st-refresh-error" role="alert">
            The refresh failed; these figures are from the last read.
          </span>
        ) : null}
      </div>
    </div>
  );
}

interface SectionsProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
  client: StatisticsClient;
}

function PlanSections({ view, params, onParams, client }: SectionsProps) {
  const selection = { view, params, onParams };
  return (
    <>
      <TimeSelection {...selection} />
      <MetricStrip {...selection} />
      {view.coverage.plans === 0 ? (
        <p className="st-empty-line">No activity in this selection.</p>
      ) : null}
      <KpiBand view={view} />
      <Findings view={view} />
      <UsageChart {...selection} />
      <DayTable {...selection} />
      <div className="st-two">
        <PhaseBreakdown view={view} />
        <ModelMix view={view} />
      </div>
      <div className="st-two">
        <ActivityHeat view={view} />
        <QuotaHeadroom view={view} />
      </div>
      <PlansTable {...selection} client={client} />
      <div className="st-two">
        <Upkeep view={view} />
        <CoverageNotes />
      </div>
    </>
  );
}

/// With no plan archived, only the stores that do not come from plans have anything to show.
function EmptySections({ view }: { view: StatsView }) {
  return (
    <>
      <StatsEmpty />
      {view.quota.length > 0 ? <QuotaHeadroom view={view} /> : null}
      {view.upkeep.length > 0 ? <Upkeep view={view} /> : null}
    </>
  );
}

/// The rate card panel's state. Choosing the cost measure with no rate entered opens it.
function useRatePanel(
  params: StatsParams,
  unrated: boolean,
  onParams: (next: StatsParams) => void,
) {
  const [open, setOpen] = useState(false);
  const change = (next: StatsParams) => {
    if (next.unit === "cost" && params.unit !== "cost" && unrated) setOpen(true);
    onParams(next);
  };
  return { open, change, toggle: () => setOpen((was) => !was), close: () => setOpen(false) };
}

/// Route `/statistics`: usage across every project on the machine, computed in the browser
/// from one read of the loom user directory.
export function StatisticsPage({ client = defaultClient }: { client?: StatisticsClient }) {
  const { data, error, status, readAt, reload } = useStatistics(client);
  const [params, onParams] = useParams();
  const rates = useAtomValue(rateCardAtom);
  const panel = useRatePanel(params, Object.keys(rates).length === 0, onParams);
  const view = useMemo(
    () => (data && readAt ? buildView(data, params, rates, readAt) : null),
    [data, params, rates, readAt],
  );

  if (!data || !view) {
    return (
      <div className="st-page st-page-pending">
        {error ? <StatsError error={error} onRetry={reload} /> : <StatsLoading />}
      </div>
    );
  }

  const archived = data.plans.length > 0;

  return (
    <div className="st-page">
      <PageHead
        view={view}
        selectable={archived}
        params={params}
        onParams={panel.change}
        ratesOpen={panel.open}
        onToggleRates={panel.toggle}
        readAt={readAt}
        reading={status === "loading"}
        failed={status === "error"}
        onRefresh={reload}
      />
      <SkippedNotice view={view} />
      {archived ? (
        <>
          <Controls view={view} params={params} onParams={panel.change} />
          {panel.open ? <RateCardPanel view={view} onClose={panel.close} /> : null}
          <PlanSections view={view} params={params} onParams={panel.change} client={client} />
        </>
      ) : (
        <EmptySections view={view} />
      )}
    </div>
  );
}
