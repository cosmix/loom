import { cn } from "cn";

import { toneClass } from "@/components/state-badge";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { WINDOW_KINDS, windowLabel, type ProviderName } from "@/lib/quota";

/// A provider with no reading, drawn with the geometry of a live `ProviderGroup`
/// (label, then a `5h` and a `7d` slot of the same widths) so nothing shifts when
/// its data arrives. The bars are empty tracks with a hatch and a dashed hairline.
/// The group is one focus stop that names the whole state, so a screen reader hears
/// it once instead of as two empty windows.
export function GhostProviderGroup({ provider, label }: { provider: ProviderName; label: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <div
          role="img"
          aria-label={`${label} limits: no reading`}
          tabIndex={0}
          className={cn(
            "quota-provider quota-ghost rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/60",
            toneClass("dimmed"),
          )}
        >
          <span className="quota-provider-label eyebrow">
            {provider}
            <span className="quota-ghost-mark">no reading</span>
          </span>
          {WINDOW_KINDS.map((kind) => (
            <span
              key={kind}
              aria-hidden="true"
              className="inline-flex items-center gap-1.5 whitespace-nowrap"
            >
              <span className="w-[2ch] font-mono text-[11px] text-muted-foreground">
                {windowLabel(kind)}
              </span>
              <span className="inline-flex w-16 flex-col gap-[2px]">
                <span className="quota-ghost-bar relative block h-[5px] overflow-hidden rounded-[1px]" />
                <span className="quota-ghost-hairline block h-px" />
              </span>
              <span className="w-[4ch] text-right font-mono text-xs text-muted-foreground">—</span>
              <span className="quota-detail min-w-[6ch]" />
            </span>
          ))}
        </div>
      </TooltipTrigger>
      <TooltipContent side="top" align="start" className="max-w-xs flex-col items-start gap-0.5">
        <p className="font-medium">No reading for {label} limits.</p>
        <p className="opacity-80">
          Loom polls them while <code>loom run</code> or <code>loom plan</code> is running and{" "}
          {label} is signed in on this machine.
        </p>
      </TooltipContent>
    </Tooltip>
  );
}
