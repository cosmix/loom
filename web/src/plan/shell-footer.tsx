import { useAtomValue } from "jotai/react";
import type { JSX } from "react";

import { useNow } from "@/components/hooks/use-now";
import { QuotaMeters } from "@/components/quota-meters";
import { summaryPanelAtom } from "@/plan/summaries/state";

/**
 * The provider limits, as the dashboard's footer draws them. The planner has no `quota_left` data,
 * so the meters take none. A provider the server reports nothing for is drawn as an empty "no
 * reading" group by the meters, not left out. The feed (`SummaryFeedHost`) fills the panel; until
 * it has answered the footer is empty rather than claiming limits are missing.
 */
export function PlanFooter(): JSX.Element | null {
  const panel = useAtomValue(summaryPanelAtom);
  const nowSecs = Math.floor(useNow() / 1000);
  if (panel === null) return null;

  return (
    <footer className="plan-footer">
      <QuotaMeters snapshot={panel.quota} quotaLeft={[]} nowSecs={nowSecs} />
    </footer>
  );
}
