import { useAtomValue } from "jotai/react";
import { useRef, useState } from "react";
import { Link, useLocation, useMatch } from "react-router";

import { ThemeToggle } from "@/aurora-ui/theme/ThemeToggle";
import { Logo } from "@/components/logo";
import { useMediaQuery } from "@/lib/use-media-query";
import { screenOfPath } from "@/plan/chat/session-home";
import { HeaderExtras } from "@/plan/header-extras";
import { ActivityPill } from "@/plan/header/activity";
import { Identity } from "@/plan/header/feature-switcher";
import { HelpButton, SettingsButton } from "@/plan/header/header-buttons";
import { useResendStoredName } from "@/plan/header/name-prompt";
import { Overflow } from "@/plan/header/overflow";
import { PersonMenu } from "@/plan/header/person-menu";
import { Presence } from "@/plan/header/presence";
import { Tabs } from "@/plan/header/tabs";
import { InboxControl } from "@/plan/inbox/inbox-control";
import { PresenceBar } from "@/plan/live/presence-bar";
import { RolesButton } from "@/plan/members/roles-button";
import { RolesDialog } from "@/plan/members/roles-dialog";
import { useMembershipEvents } from "@/plan/members/use-membership-events";
import { featuresAtom, serverInfoAtom } from "@/plan/state/atoms";

import "./header.css";

/** Below this the hosted presence bar gets its own row and the secondary controls move to More. */
const WIDE_QUERY = "(min-width: 1024px)";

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
 * One mount for the whole header: the tab's presence and follow live as long as it does, so the
 * breakpoint only moves where the bar is drawn (the cluster's slot or the narrow row).
 */
function HeaderPresence({ narrow, slots }: { narrow: boolean; slots: PresenceSlots }) {
  const { pathname } = useLocation();
  const { feature } = screenOfPath(pathname);
  const features = useAtomValue(featuresAtom);
  return (
    <PresenceBar
      feature={features.some((item) => item.feature === feature) ? feature : null}
      placement={narrow ? "row" : "cluster"}
      container={narrow ? slots.row : slots.cluster}
    />
  );
}

type PresenceSlots = { cluster: HTMLElement | null; row: HTMLElement | null };

function usePresenceSlots() {
  const [cluster, setCluster] = useState<HTMLElement | null>(null);
  const [row, setRow] = useState<HTMLElement | null>(null);
  return { slots: { cluster, row }, setCluster, setRow };
}

function HeaderControls({
  narrow,
  sample,
  hosted,
  presenceSlot,
  onOpenSettings,
  onOpenHelp,
}: HeaderActions & {
  narrow: boolean;
  sample: boolean;
  hosted: boolean;
  presenceSlot: (element: HTMLElement | null) => void;
}) {
  const roles = useHeaderRoles();
  const { open } = roles;
  return (
    <div className="plan-header-controls header-controls">
      <ActivityPill compact={narrow} sample={sample} />
      {narrow ? (
        <Overflow
          hosted={hosted}
          onOpenSettings={onOpenSettings}
          onOpenHelp={onOpenHelp}
          roles={open ? { open, trigger: roles.trigger } : undefined}
        />
      ) : (
        <>
          {hosted && <InboxControl />}
          <Tabs />
          {hosted ? (
            !sample && <span className="plan-presence-slot" ref={presenceSlot} />
          ) : (
            <Presence />
          )}
          {open && <RolesButton onClick={open} ref={roles.trigger} />}
          <PersonMenu />
          <ThemeToggle />
          <SettingsButton onClick={onOpenSettings} />
          <HelpButton onClick={onOpenHelp} />
        </>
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
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const presence = usePresenceSlots();
  useResendStoredName();
  useMembershipEvents();

  return (
    <header className="plan-header">
      <div className="mx-auto w-full max-w-[1920px]">
        <div className="plan-appbar">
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
          <Identity />
          <HeaderControls
            narrow={narrow}
            sample={sample}
            hosted={hosted}
            presenceSlot={presence.setCluster}
            onOpenSettings={onOpenSettings}
            onOpenHelp={onOpenHelp}
          />
        </div>
        {narrow && hosted && !sample && <div className="plan-people-row" ref={presence.setRow} />}
      </div>
      {hosted && !sample && <HeaderPresence narrow={narrow} slots={presence.slots} />}
    </header>
  );
}
