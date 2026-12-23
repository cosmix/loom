import { cn } from "cn";

import { StateBadge, toneClass } from "@/components/state-badge";
import { Separator } from "@/components/ui/separator";
import type { Tone } from "@/lib/format";
import { DISPLAY_LEGEND, type StageStateMeta } from "@/lib/states";

/// The activity column's vocabulary (`legend.rs` `activity_lines`, plus the
/// `crashed` cell from `cells.rs`).
const ACTIVITY: { word: string; tone: Tone; meaning: string }[] = [
  { word: "working", tone: "completed", meaning: "the session used a tool recently" },
  { word: "idle", tone: "dimmed", meaning: "alive, nothing happening" },
  { word: "quiet", tone: "dimmed", meaning: "no recent heartbeat" },
  {
    word: "busy",
    tone: "completed",
    meaning: "a foreground command is still making progress, within a bounded hold",
  },
  {
    word: "stale",
    tone: "warning",
    meaning:
      "heartbeat budget exceeded with no verified progress; a long tool call can still read stale",
  },
  { word: "orphaned", tone: "blocked", meaning: "executing with no session record" },
  { word: "crashed", tone: "blocked", meaning: "the session process died" },
  {
    word: "writing contract tests",
    tone: "contract",
    meaning:
      "a contract writer is writing the stage's failing contract tests beside the implementers; the card glows purple until the contracts freeze",
  },
  {
    word: "contracts written, testing 9/11 · 6m12s",
    tone: "contract",
    meaning:
      "the writer froze its contracts and loom is running them, 9 of 11 done so far; the writer is waiting, so its silence is expected (waiting to test while the run is queued)",
  },
];

/// Where `legend.rs` draws its "needs you" rule: after the seventh state.
const NEEDS_YOU_FROM = 7;

/// The complete state key remains a standalone topic in the help guide.
export function LegendTopic() {
  return (
    <div className="space-y-5">
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-sm">
        {DISPLAY_LEGEND.slice(0, NEEDS_YOU_FROM).map((entry) => (
          <LegendRow key={entry.status} entry={entry} />
        ))}
        <div className={cn("col-span-2 mt-2 eyebrow", toneClass("blocked"))}>needs you</div>
        {DISPLAY_LEGEND.slice(NEEDS_YOU_FROM).map((entry) => (
          <LegendRow key={entry.status} entry={entry} />
        ))}
      </dl>
      <Separator />
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        <dt className="eyebrow col-span-2">activity</dt>
        {ACTIVITY.map(({ word, tone, meaning }) => (
          <ActivityRow key={word} word={word} tone={tone} meaning={meaning} />
        ))}
        <dt className="eyebrow col-span-2 mt-2">context</dt>
        <dd className="col-span-2 text-muted-foreground">
          resident tokens of the stage's session against its ceiling
        </dd>
        <dt className="eyebrow col-span-2 mt-2">tokens</dt>
        <dd className="col-span-2 text-muted-foreground">
          fresh tokens per minute (uncached input + cache writes + output), 5 min average; the 5h
          time left is at the last 30 min average
        </dd>
      </dl>
    </div>
  );
}

function LegendRow({ entry }: { entry: StageStateMeta }) {
  return (
    <div className="contents">
      <dt>
        <StateBadge status={entry.status} />
      </dt>
      <dd className="text-muted-foreground">{entry.legend}</dd>
    </div>
  );
}

function ActivityRow({ word, tone, meaning }: { word: string; tone: Tone; meaning: string }) {
  return (
    <>
      <dt className={cn("font-medium", toneClass(tone))}>{word}</dt>
      <dd className="text-muted-foreground">{meaning}</dd>
    </>
  );
}
