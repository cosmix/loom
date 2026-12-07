import { useAtomValue } from "jotai/react";
import { useRef, useState } from "react";
import { Link, useLocation, useMatch } from "react-router";

import { Logo } from "@/components/logo";
import { useMediaQuery } from "@/lib/use-media-query";
import { screenOfPath } from "@/plan/chat/session-home";
import { HeaderExtras } from "@/plan/header-extras";
import { ActivityPill } from "@/plan/header/activity";
import { Identity } from "@/plan/header/feature-switcher";
import {
  useHeaderFold,
  usePeopleRow,
  usePeopleWidth,
  WIDE_QUERY,
  type Fold,
} from "@/plan/header/fold";
import { HeaderTips, HelpButton, SettingsButton, ThemeButton } from "@/plan/header/header-buttons";
import { useResendStoredName } from "@/plan/header/name-prompt";
import { Overflow } from "@/plan/header/overflow";
import { PersonMenu } from "@/plan/header/person-menu";
import { Presence } from "@/plan/header/presence";
import { InboxControl } from "@/plan/inbox/inbox-control";
import { PresenceBar } from "@/plan/live/presence-bar";
import { RolesButton } from "@/plan/members/roles-button";
import { RolesDialog } from "@/plan/members/roles-dialog";
import { useMembershipEvents } from "@/plan/members/use-membership-events";
import { featuresAtom, serverInfoAtom } from "@/plan/state/atoms";

import "./header.css";
import "./header-menu.css";

type HeaderActions = { onOpenSettings: () => void; onOpenHelp: () => void };

function useHeaderRoles() {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const features = useAtomValue(featuresAtom);
  const routeFeature = useMatch("/f/:feature/*")?.params.feature;
  const feature =
    hosted && !hosted.open && features.some((item) => item.feature === routeFeature)
      ? routeFeature
      : undefined;
  const [openFeature, setOpenFeature] = useState<string>();
  const trigger = useRef<HTMLButtonElement>(null);
  if (openFeature !== undefined && openFeature !== feature) setOpenFeature(undefined);
  return {
    feature: openFeature === feature ? openFeature : undefined,
    open: feature === undefined ? undefined : () => setOpenFeature(feature),
    close: () => setOpenFeature(undefined),
    trigger,
  };
}

/**
 * One mount for the whole header: the tab's presence and follow live as long as it does, so a
 * breakpoint only moves where the bar is drawn (the cluster's slot or the row under the app bar).
 */
function HeaderPresence({ row, slots }: { row: boolean; slots: PresenceSlots }) {
  const { pathname } = useLocation();
  const { feature } = screenOfPath(pathname);
  const features = useAtomValue(featuresAtom);
  return (
    <PresenceBar
      feature={features.some((item) => item.feature === feature) ? feature : null}
      placement={row ? "row" : "cluster"}
      container={row ? slots.row : slots.cluster}
    />
  );
}

type PresenceSlots = { cluster: HTMLElement | null; row: HTMLElement | null };

function usePresenceSlots() {
  const [cluster, setCluster] = useState<HTMLElement | null>(null);
  const [row, setRow] = useState<HTMLElement | null>(null);
  return { slots: { cluster, row }, setCluster, setRow };
}

type ClusterProps = HeaderActions & {
  sample: boolean;
  hosted: boolean;
  peopleRow: boolean;
  presenceSlot: (element: HTMLElement | null) => void;
};

/**
 * The cluster's groups in the bar (DESIGN.md, Header): the people here, then your own things.
 * Each word folds to its glyph at the step `fold.ts` names.
 */
function BarGroups({
  fold,
  roles,
  sample,
  hosted,
  peopleRow,
  presenceSlot,
  onOpenSettings,
  onOpenHelp,
}: ClusterProps & { fold: Fold; roles: ReturnType<typeof useHeaderRoles> }) {
  return (
    <>
      <div className="plan-header-group" data-group="people">
        {hosted ? (
          !sample && !peopleRow && <span className="plan-presence-slot" ref={presenceSlot} />
        ) : (
          <Presence />
        )}
        {roles.open && <RolesButton onClick={roles.open} ref={roles.trigger} folded={fold >= 2} />}
      </div>
      <div className="plan-header-group" data-group="mine">
        {hosted && <InboxControl folded={fold >= 3} />}
        <PersonMenu folded={fold >= 2} />
        <ThemeButton />
        <SettingsButton onClick={onOpenSettings} folded={fold >= 1} />
        <HelpButton onClick={onOpenHelp} folded={fold >= 1} />
      </div>
    </>
  );
}

function HeaderControls({
  narrow,
  peopleWidth,
  ...cluster
}: ClusterProps & { narrow: boolean; peopleWidth: number }) {
  const { sample, hosted, onOpenSettings, onOpenHelp } = cluster;
  const roles = useHeaderRoles();
  const fold = useHeaderFold(hosted, peopleWidth);
  const { open } = roles;
  return (
    <div
      className="plan-header-controls header-controls"
      data-fold={narrow ? undefined : fold}
      data-narrow={narrow ? "" : undefined}
    >
      <ActivityPill compact={narrow || fold >= 3} sample={sample} />
      {narrow ? (
        <Overflow
          hosted={hosted}
          onOpenSettings={onOpenSettings}
          onOpenHelp={onOpenHelp}
          roles={open ? { open, trigger: roles.trigger } : undefined}
        />
      ) : (
        <BarGroups {...cluster} fold={fold} roles={roles} />
      )}
      {/* Last, at the right edge, where the chat panel opens. It shows only where the dock mounts a sheet or the panel is collapsed. */}
      {!sample && <HeaderExtras />}
      {roles.feature !== undefined && (
        <RolesDialog
          feature={roles.feature}
          onClose={roles.close}
          restoreFocus={() => roles.trigger.current?.focus()}
        />
      )}
    </div>
  );
}

function LogoLink() {
  return (
    <Link
      to="/"
      className="plan-logo-link"
      aria-label="Loom planner home"
      aria-description="Feature Planner beta"
    >
      <Logo className="plan-logo" />
      <span className="plan-product-mark">
        <span className="plan-product-name">
          <span>Feature</span>
          <strong>Planner</strong>
        </span>
        <span className="plan-beta" aria-hidden="true">
          β
        </span>
      </span>
    </Link>
  );
}

/**
 * `sample` leaves out the controls that fetch and subscribe to live state (activity rows, summary
 * rebuilds, chat), for Help scenes that draw the header over seeded atoms.
 */
export function PlanHeader({
  onOpenSettings,
  onOpenHelp,
  sample = false,
}: HeaderActions & { sample?: boolean }) {
  const narrow = !useMediaQuery(WIDE_QUERY);
  const peopleRow = usePeopleRow(narrow);
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const presence = usePresenceSlots();
  const peopleWidth = usePeopleWidth(presence.slots.cluster);
  useResendStoredName();
  useMembershipEvents();

  return (
    <header className="plan-header">
      <div className="mx-auto w-full max-w-[1920px]">
        <div className="plan-appbar">
          <LogoLink />
          <Identity views={!narrow} />
          <HeaderTips>
            <HeaderControls
              narrow={narrow}
              sample={sample}
              hosted={hosted}
              peopleRow={peopleRow}
              peopleWidth={peopleWidth}
              presenceSlot={presence.setCluster}
              onOpenSettings={onOpenSettings}
              onOpenHelp={onOpenHelp}
            />
          </HeaderTips>
        </div>
        {peopleRow && hosted && !sample && (
          <div className="plan-people-row" ref={presence.setRow} />
        )}
      </div>
      {hosted && !sample && <HeaderPresence row={peopleRow} slots={presence.slots} />}
    </header>
  );
}
