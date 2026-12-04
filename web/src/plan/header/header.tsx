import { useAtomValue } from "jotai/react";
import { EllipsisIcon } from "lucide-react";
import { useRef, useState, type Ref } from "react";
import { Link, useLocation, useMatch } from "react-router";

import { ThemeToggle } from "@/aurora-ui/theme/ThemeToggle";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import { useMediaQuery } from "@/lib/use-media-query";
import { screenOfPath } from "@/plan/chat/session-home";
import { HeaderExtras } from "@/plan/header-extras";
import { ActivityPill } from "@/plan/header/activity";
import { Identity } from "@/plan/header/feature-switcher";
import { HelpButton, SettingsButton } from "@/plan/header/header-buttons";
import { useResendStoredName } from "@/plan/header/name-prompt";
import { Overflow } from "@/plan/header/overflow";
import { PersonMenu } from "@/plan/header/person-menu";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { Presence } from "@/plan/header/presence";
import { Tabs } from "@/plan/header/tabs";
import { PresenceBar } from "@/plan/live/presence-bar";
import { RolesButton } from "@/plan/members/roles-button";
import { RolesDialog } from "@/plan/members/roles-dialog";
import { useMembershipEvents } from "@/plan/members/use-membership-events";
import { featuresAtom, serverInfoAtom } from "@/plan/state/atoms";

import "./header.css";

/** Below this the hosted presence bar gets its own row and the secondary controls move to More. */
const WIDE_QUERY = "(min-width: 1024px)";

type HeaderActions = { onOpenSettings: () => void; onOpenHelp: () => void };
type OverflowRoles = { open: () => void; trigger: Ref<HTMLButtonElement> };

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

function HostedOverflow({
  onOpenSettings,
  onOpenHelp,
  roles,
}: HeaderActions & { roles?: OverflowRoles }) {
  const [open, setOpen] = useState(false);
  const openingRoles = useRef(false);
  const afterClose = (action: () => void) => () => {
    setOpen(false);
    action();
  };
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          ref={roles?.trigger}
          variant="ghost"
          size="icon-sm"
          data-look="quiet"
          className="plan-button"
          aria-label="More"
        >
          <EllipsisIcon aria-hidden="true" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        data-loom-plan
        aria-label="More"
        className="header-controls plan-overflow"
        onCloseAutoFocus={(event) => {
          if (openingRoles.current) event.preventDefault();
          openingRoles.current = false;
        }}
      >
        <Tabs onSelect={() => setOpen(false)} />
        <div className="plan-overflow-row">
          {roles && (
            <RolesButton
              onClick={afterClose(() => {
                openingRoles.current = true;
                roles.open();
              })}
            />
          )}
          <PersonMenu onChangeNickname={() => setOpen(false)} />
          <ThemeToggle />
          <SettingsButton onClick={afterClose(onOpenSettings)} />
          <HelpButton onClick={afterClose(onOpenHelp)} />
        </div>
      </PopoverContent>
    </Popover>
  );
}

function HeaderPresence() {
  const { pathname } = useLocation();
  const { feature } = screenOfPath(pathname);
  const features = useAtomValue(featuresAtom);
  return (
    <PresenceBar feature={features.some((item) => item.feature === feature) ? feature : null} />
  );
}

function HeaderControls({
  narrow,
  sample,
  hosted,
  onOpenSettings,
  onOpenHelp,
}: HeaderActions & { narrow: boolean; sample: boolean; hosted: boolean }) {
  const roles = useHeaderRoles();
  const { open } = roles;
  const More = hosted ? HostedOverflow : Overflow;
  return (
    <div className="plan-header-controls header-controls">
      <ActivityPill compact={narrow} sample={sample} />
      {narrow ? (
        <More
          onOpenSettings={onOpenSettings}
          onOpenHelp={onOpenHelp}
          roles={open ? { open, trigger: roles.trigger } : undefined}
        />
      ) : (
        <>
          <Tabs />
          {hosted ? !sample && <HeaderPresence /> : <Presence />}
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
            onOpenSettings={onOpenSettings}
            onOpenHelp={onOpenHelp}
          />
        </div>
        {narrow && hosted && !sample && (
          <div className="live-presence-compact">
            <HeaderPresence />
          </div>
        )}
      </div>
    </header>
  );
}
