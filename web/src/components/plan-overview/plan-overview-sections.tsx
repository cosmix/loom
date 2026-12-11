import type { PlanStats } from "@/api/schema";

import { ModelsTable } from "./models-table";
import { PlanFooter } from "./plan-footer";
import { PlanTimeline } from "./plan-timeline";
import { PlanKpis, TokenMix } from "./plan-totals";
import "./plan-overview.css";
import "./plan-overview-data.css";

/// The frame of a plan's statistics dialog: header, scrolling body, footer. The class is also the
/// query container of the sheets and the scope of their phase colours.
export const OVERVIEW_FRAME =
  "plan-overview max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)_auto] gap-0 overflow-hidden p-0 sm:max-w-[min(980px,calc(100%-2rem))]";

/// The scrolling body and the footer of a finished plan's statistics.
export function PlanOverviewSections({ record }: { record: PlanStats }) {
  return (
    <>
      <div className="po-body" tabIndex={0} role="region" aria-label="Plan statistics">
        <PlanKpis record={record} />
        <TokenMix record={record} />
        <PlanTimeline record={record} />
        <ModelsTable record={record} />
      </div>
      <PlanFooter record={record} />
    </>
  );
}
