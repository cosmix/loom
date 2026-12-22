import { cn } from "cn";
import { TriangleAlertIcon } from "lucide-react";

import type { ProviderQuota, QuotaLeft, QuotaSnapshot, WindowKind } from "@/api/schema";
import { GhostProviderGroup, GhostTrack } from "@/components/quota-ghost";
import { toneClass } from "@/components/state-badge";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { formatStamp, type Tone } from "@/lib/format";
import {
  ageText,
  displayPercent,
  PROVIDERS,
  quotaHealth,
  resetText,
  WINDOW_KINDS,
  windowLabel,
  windowOf,
  type ProviderName,
  type QuotaHealth,
} from "@/lib/quota";
import { quotaLeftText } from "@/lib/tokens";
import "./quota-meters.css";

const HEALTH_TONE: Record<QuotaHealth, Tone> = {
  green: "completed",
  yellow: "warning",
  red: "blocked",
};

const WINDOW_SECS: Record<WindowKind, number> = {
  "five-hour": 18000,
  "seven-day": 604800,
};

function localTime(epochSecs: number): string {
  return formatStamp(epochSecs * 1000);
}

/// Provider quota for the status bar: one group per provider, each with a
/// `5h` and a `7d` slot. Every slot is a two-line gauge — a notched usage bar
/// that fills in the health tone over a hairline that drains as the window's
/// reset approaches — with the percent and countdown printed beside it, so a
/// window that reports later drops into place without moving its neighbours.
/// Claude or Codex with no reading at all is drawn as a ghost group of the same size; agy draws
/// nothing until it has one.
export function QuotaMeters({
  snapshot,
  quotaLeft = [],
  nowSecs,
  className,
}: {
  snapshot: QuotaSnapshot;
  quotaLeft?: readonly QuotaLeft[];
  nowSecs: number;
  className?: string;
}) {
  return (
    <div className={cn("quota-meters", className)}>
      <div className="quota-providers">
        {PROVIDERS.map(({ name, label, ghost }) => {
          const quota = snapshot[name] ?? null;
          if (quota === null) {
            return ghost ? <GhostProviderGroup key={name} provider={name} label={label} /> : null;
          }
          return (
            <ProviderGroup
              key={name}
              provider={name}
              quota={quota}
              left={quotaLeft.find((entry) => entry.provider === name)}
              nowSecs={nowSecs}
            />
          );
        })}
      </div>
    </div>
  );
}

function ProviderGroup({
  provider,
  quota,
  left,
  nowSecs,
}: {
  provider: ProviderName;
  quota: ProviderQuota;
  left: QuotaLeft | undefined;
  nowSecs: number;
}) {
  const age = ageText(quota.observed_at, nowSecs);
  return (
    <div data-stale={age === null ? undefined : ""} className="quota-provider group">
      <span className="quota-provider-label eyebrow">
        {provider}
        {quota.error !== null && <QuotaError provider={provider} text={quota.error} />}
        {age !== null && <span className="tracking-normal normal-case"> · {age}</span>}
      </span>
      {WINDOW_KINDS.map((kind) => (
        <QuotaGauge
          key={kind}
          provider={provider}
          quota={quota}
          kind={kind}
          left={kind === "five-hour" ? left : undefined}
          nowSecs={nowSecs}
          age={age}
        />
      ))}
    </div>
  );
}

/// One window slot. A missing window keeps the slot's width and shows a
/// dimmed `—` where the percent would be.
function QuotaGauge({
  provider,
  quota,
  kind,
  left,
  nowSecs,
  age,
}: {
  provider: ProviderName;
  quota: ProviderQuota;
  kind: WindowKind;
  left: QuotaLeft | undefined;
  nowSecs: number;
  age: string | null;
}) {
  const reading = windowOf(quota, kind);
  const label = windowLabel(kind);
  const percent = reading === null ? null : displayPercent(reading.used_percent);
  const tone: Tone = reading === null ? "dimmed" : HEALTH_TONE[quotaHealth(reading.used_percent)];
  const resetsAt = reading === null ? null : reading.resets_at;
  const reset = resetText(resetsAt, nowSecs);
  const remaining =
    resetsAt === null ? 0 : Math.max(0, Math.min(1, (resetsAt - nowSecs) / WINDOW_SECS[kind]));
  const usage = percent === null ? "no reading" : `${percent}% used`;
  const timeLeft = left === undefined ? null : quotaLeftText(left);
  const ariaLabel = [
    `${provider} ${label} window ${usage}`,
    reset === null ? null : reset === "now" ? "resets now" : `resets in ${reset}`,
    timeLeft === null ? null : timeLeft.text,
    age === null ? null : `reading ${age}`,
  ]
    .filter((part) => part !== null)
    .join(", ");

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={ariaLabel}
          tabIndex={0}
          className={cn(
            "quota-window inline-flex items-center gap-1.5 rounded-sm whitespace-nowrap outline-none focus-visible:ring-2 focus-visible:ring-ring/60",
            toneClass(tone),
          )}
        >
          <span className="w-[2ch] font-mono text-[11px] text-muted-foreground">{label}</span>
          {percent === null ? (
            <GhostTrack />
          ) : (
            <span
              aria-hidden="true"
              className="inline-flex min-w-0 flex-1 flex-col gap-[2px] group-data-stale:opacity-60"
            >
              <span className="quota-bar relative block h-[5px] overflow-hidden rounded-[1px] bg-(--tone)/25">
                <span
                  className="quota-fill absolute inset-y-0 left-0 bg-(--tone)"
                  style={{ width: `${percent}%` }}
                />
              </span>
              <span className="relative block h-px bg-border">
                <span
                  className="quota-fill absolute inset-y-0 left-0 bg-muted-foreground"
                  style={{ width: `${remaining * 100}%` }}
                />
              </span>
            </span>
          )}
          <span className="w-[4ch] text-right font-mono text-xs tabular-nums group-data-stale:text-muted-foreground">
            {percent === null ? "—" : `${percent}%`}
          </span>
          <span className="quota-detail min-w-[6ch] font-mono text-[11px] tabular-nums text-muted-foreground">
            <span>{reset}</span>
            {timeLeft !== null && (
              <span
                title="At the last 30 min average"
                className={cn(
                  "quota-forecast font-mono text-[11px] tabular-nums",
                  toneClass(timeLeft.tone),
                )}
              >
                {timeLeft.text}
              </span>
            )}
          </span>
        </span>
      </TooltipTrigger>
      <TooltipContent side="top" align="start" className="flex-col items-start gap-0.5">
        <p className="font-medium">
          {provider} · {label} window · {usage}
        </p>
        {reading === null && (
          <p className="opacity-80">The provider did not report a {label} quota.</p>
        )}
        {timeLeft !== null && (
          <p className="opacity-80">{timeLeft.text} at the last 30 min average</p>
        )}
        {resetsAt !== null && <p className="opacity-80">resets {localTime(resetsAt)}</p>}
        <p className="opacity-80">
          observed {localTime(quota.observed_at)}
          {age !== null && ` · ${age}`}
        </p>
        {quota.plan !== null && <p className="opacity-80">plan {quota.plan}</p>}
      </TooltipContent>
    </Tooltip>
  );
}

function QuotaError({ provider, text }: { provider: ProviderName; text: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={`${provider} quota error: ${text}`}
          tabIndex={0}
          className={cn(
            "quota-error ml-1 inline-flex size-4 cursor-help items-center justify-center rounded-sm align-middle outline-none focus-visible:ring-2 focus-visible:ring-ring/60",
            toneClass("warning"),
          )}
        >
          <TriangleAlertIcon aria-hidden="true" className="size-3 shrink-0" />
        </span>
      </TooltipTrigger>
      <TooltipContent side="top" align="start" className="max-w-sm wrap-anywhere">
        {text}
      </TooltipContent>
    </Tooltip>
  );
}
