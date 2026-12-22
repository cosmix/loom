import { useAtomValue } from "jotai/react";
import { useEffect, useState } from "react";
import { Outlet, useLocation } from "react-router";

import { ErrorBoundary } from "@/aurora-ui/feedback/ErrorBoundary";
import { isTyping } from "@/lib/is-typing";

import { Header } from "@/components/header";
import { useNow } from "@/components/hooks/use-now";
import { HelpDialog } from "@/components/help-dialog";
import { PlanOverviewDialog } from "@/components/plan-overview/plan-overview-dialog";
import { planStatsAtom } from "@/components/plan-overview/plan-stats-atom";
import { QuotaMeters } from "@/components/quota-meters";
import { SettingsDialog } from "@/components/settings-dialog";
import { StageModal } from "@/components/stage-modal";
import { TooltipProvider } from "@/components/ui/tooltip";
import { snapshotAtom } from "@/state/atoms";

/// Header, routed body, footer, the stage dialog (`?stage=<id>` on any
/// route), the settings dialog (`?settings=1`), and the help dialog
/// with its `?` shortcut. A finished plan's locked overview replaces all
/// three while the daemon reports one. Each route sets its
/// own width: the overview runs wide, the ledger and stage pages are bounded.
export function Shell() {
  const [helpOpen, setHelpOpen] = useState(false);
  const { pathname } = useLocation();
  const planStats = useAtomValue(planStatsAtom);
  const locked = planStats !== null;

  // A finished plan's overview owns the screen: the help dialog closes, and neither the
  // header's help button nor the `?` shortcut opens another modal over it.
  useEffect(() => {
    if (locked) setHelpOpen(false);
  }, [locked]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (locked) return;
      if (event.key !== "?" || event.altKey || event.ctrlKey || event.metaKey) return;
      if (isTyping(event.target)) return;
      event.preventDefault();
      setHelpOpen((open) => !open);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [locked]);

  return (
    <TooltipProvider delayDuration={250}>
      <div className="flex h-dvh flex-col" inert={locked}>
        <Header onOpenHelp={() => !locked && setHelpOpen(true)} />
        {/* `relative` makes main the containing block of absolutely positioned descendants
            (`sr-only` text among them), so they scroll inside it instead of stretching the page. */}
        <main className="relative flex min-h-0 w-full flex-1 flex-col overflow-y-auto">
          <ErrorBoundary resetKey={pathname}>
            <Outlet />
          </ErrorBoundary>
        </main>
        <Footer />
        {planStats ? (
          <PlanOverviewDialog record={planStats} />
        ) : (
          <>
            <StageModal />
            <SettingsDialog />
            <HelpDialog open={helpOpen} onOpenChange={setHelpOpen} />
          </>
        )}
      </div>
    </TooltipProvider>
  );
}

/// Provider quota gauges on the left (Claude or Codex with no data shows as an empty
/// "no reading" group; agy shows only once it has a reading), and the loom version at the right end. The header still owns help access and
/// feed status.
function Footer() {
  const snapshot = useAtomValue(snapshotAtom);
  const now = useNow();
  const nowSecs = Math.floor(now / 1000);
  if (snapshot === null) return null;

  return (
    <footer className="z-10 border-t border-border bg-background/90 backdrop-blur-sm">
      <div className="mx-auto grid w-full max-w-[1920px] grid-cols-1 items-center gap-x-6 gap-y-1 px-4 py-2.5 text-xs text-muted-foreground sm:px-6 lg:grid-cols-[minmax(0,1fr)_auto]">
        <QuotaMeters
          snapshot={snapshot.status.quota}
          quotaLeft={snapshot.status.tokens?.quota_left ?? []}
          nowSecs={nowSecs}
        />
        <span
          className="col-start-1 justify-self-end font-mono text-[11px] text-muted-foreground lg:col-start-2 lg:border-l lg:border-hairline lg:pl-5"
          title="loom version"
        >
          v{snapshot.version}
        </span>
      </div>
    </footer>
  );
}
