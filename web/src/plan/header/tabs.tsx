import { Check } from "lucide-react";
import { Link, useLocation } from "react-router";

import { Button } from "@/components/ui/button";
import { isPlanTabActive, PLAN_TABS, type PlanTab } from "@/plan/tabs";
import { VIEW_GLYPHS, type ViewId } from "@/plan/ui/glyphs";

function isViewId(id: string): id is ViewId {
  return Object.hasOwn(VIEW_GLYPHS, id);
}

function ViewTab({
  tab,
  pathname,
  menu,
  onSelect,
}: {
  tab: PlanTab;
  pathname: string;
  menu: boolean;
  onSelect?: () => void;
}) {
  const Icon = isViewId(tab.id) ? VIEW_GLYPHS[tab.id] : undefined;
  const active = isPlanTabActive(tab, pathname);
  return (
    <Button asChild variant="ghost" data-look="quiet" className="plan-button">
      <Link to={tab.path} onClick={onSelect} aria-current={active ? "page" : undefined}>
        {Icon && <Icon aria-hidden="true" />}
        <span>{tab.label}</span>
        {menu && active && <Check aria-hidden="true" />}
      </Link>
    </Button>
  );
}

/**
 * The registered views, as quiet links in the bar, the current one filled. `menu` is the More
 * menu's rows, where the current view ends in a check as the switcher's current feature does.
 */
export function Tabs({
  tabs = PLAN_TABS,
  menu = false,
  onSelect,
}: {
  tabs?: PlanTab[];
  menu?: boolean;
  onSelect?: () => void;
}) {
  const { pathname } = useLocation();
  if (!tabs.length) return null;
  return (
    <nav aria-label="Views" className="plan-views">
      {tabs.map((tab) => (
        <ViewTab key={tab.id} tab={tab} pathname={pathname} menu={menu} onSelect={onSelect} />
      ))}
    </nav>
  );
}
