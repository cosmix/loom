import { cn } from "cn";
import { Clock, FilePen, FilePlus, TriangleAlert } from "lucide-react";
import { useId, type JSX, type ReactNode } from "react";

import { DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";

import { Untrusted } from "../visible-controls";

const PressureMark = OTHER_GLYPHS.pressureTested;

/** What the hero says about the reviews, by how many reviewers besides Claude will run. */
const HERO_WORDS = [
  "Claude reviews the plan and edits it.",
  "Two reviewers read the plan at once, then an editor addresses both reviews.",
  "Three reviewers read the plan at once, then an editor addresses the three reviews.",
] as const;

/** What the consequences say each round runs, by the same count. */
const ROUND_WORDS = [
  "one Claude review.",
  "two reviews then an address step.",
  "three reviews then an address step.",
] as const;

/** `reviewers` is how many of Codex and Agy will run, 0 to 2. */
export function PressureHero({ reviewers }: { reviewers: number }): JSX.Element {
  return (
    <div className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3.5 border-b border-hairline bg-[radial-gradient(120%_160%_at_0%_0%,color-mix(in_oklch,var(--primary)_16%,var(--card))_0%,var(--card)_62%)] px-5 pt-[18px] pb-4">
      <span className="flex size-11 shrink-0 items-center justify-center rounded-[12px] bg-[color-mix(in_oklch,var(--primary)_28%,transparent)] text-primary">
        {/* The dialog's mark, not work in progress: the pressure-tested flask, still. */}
        <PressureMark className="size-6" aria-hidden="true" />
      </span>
      <div className="min-w-0 space-y-0.5">
        <DialogTitle className="text-[17px] font-[650]">Pressure-test a plan</DialogTitle>
        <DialogDescription className="text-[13px]">{HERO_WORDS[reviewers]}</DialogDescription>
      </div>
      {/* Room for the dialog's close button, which sits over the hero's right edge. */}
      <span aria-hidden="true" className="w-7" />
    </div>
  );
}

const ROUND_CHOICES = [1, 2, 3] as const;

/** The label row of "What happens": the section name, then Rounds with its 1, 2, 3 pill group. */
export function PressureRounds({
  rounds,
  setRounds,
}: {
  rounds: number;
  setRounds: (rounds: number) => void;
}): JSX.Element {
  const labelId = useId();
  return (
    <div className="flex flex-wrap items-center justify-between gap-2">
      <h3 className="text-sm font-semibold">What happens</h3>
      <div className="flex items-center gap-2">
        <span id={labelId} className="text-[13px] font-medium text-muted-foreground">
          Rounds
        </span>
        <div
          role="group"
          aria-labelledby={labelId}
          className="flex rounded-full bg-background p-[3px] ring-1 ring-hairline"
        >
          {ROUND_CHOICES.map((value) => (
            <button
              key={value}
              type="button"
              aria-pressed={rounds === value}
              onClick={() => setRounds(value)}
              className={cn(
                "h-[26px] w-[30px] rounded-full text-[13px] font-medium focus-visible:outline-2 focus-visible:outline-ring",
                rounds === value
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:bg-muted hover:text-foreground",
              )}
            >
              {value}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

function Fact({
  icon,
  className,
  children,
}: {
  icon: ReactNode;
  className?: string;
  children: ReactNode;
}): JSX.Element {
  return (
    <li className={cn("flex items-start gap-2 text-[13px] text-muted-foreground", className)}>
      <span aria-hidden="true" className="mt-0.5 inline-flex shrink-0 [&_svg]:size-3.5">
        {icon}
      </span>
      <span className="min-w-0 [overflow-wrap:anywhere]">{children}</span>
    </li>
  );
}

function MissingNote({ reason, children }: { reason: string; children: ReactNode }): JSX.Element {
  return (
    <p className="flex items-start gap-2 text-[13px]">
      <TriangleAlert
        aria-hidden="true"
        className="mt-0.5 size-3.5 shrink-0 text-(--tone-warning)"
      />
      <span className="min-w-0 [overflow-wrap:anywhere]">
        <Untrusted text={reason} /> {children}
      </span>
    </p>
  );
}

/**
 * Says what a missing Codex leaves out of the run; `reason` is the server's sentence. With agy
 * missing too the run is the Claude review only, and this note alone says so.
 */
export function CodexMissingNote({
  reason,
  claudeOnly,
}: {
  reason: string;
  claudeOnly: boolean;
}): JSX.Element {
  return (
    <MissingNote reason={reason}>
      {claudeOnly
        ? "This run is the Claude review only: no second review and no address step."
        : "This run has no Codex review."}
    </MissingNote>
  );
}

/** Says what a missing agy leaves out of the run; `reason` is the server's sentence. */
export function AgyMissingNote({
  reason,
  claudeOnly,
}: {
  reason: string;
  claudeOnly: boolean;
}): JSX.Element {
  return (
    <MissingNote reason={reason}>
      {claudeOnly
        ? "This run is the Claude review only: no second review and no address step."
        : "This run has no Agy review."}
    </MissingNote>
  );
}

/**
 * What the run changes. The time fact names no minutes: the server sends no duration to quote.
 * `chatName` is the open authoring chat that the run ends first, or null when none is open.
 * `pausesChats` says the run pauses a feature's open chat (the server counts them), and takes that
 * line's place. `reviewers` is how many of Codex and Agy will run, 0 to 2.
 */
export function PressureConsequences({
  rounds,
  chatName,
  pausesChats,
  reviewers,
}: {
  rounds: number;
  chatName: string | null;
  pausesChats: boolean;
  reviewers: number;
}): JSX.Element {
  const chosenRounds = `${rounds} ${rounds === 1 ? "round" : "rounds"}`;
  return (
    <ul aria-label="Consequences" className="grid gap-x-6 gap-y-2.5 sm:grid-cols-2">
      <Fact icon={<Clock />}>
        <strong className="font-semibold text-foreground">Takes time. </strong>
        <span>
          This takes a while. Time grows with the {chosenRounds}, each round running{" "}
          {ROUND_WORDS[reviewers]}
        </span>
      </Fact>
      <Fact icon={<FilePen />}>
        <strong className="font-semibold text-foreground">Edits</strong> the plan and its brief
        bundle
      </Fact>
      <Fact icon={<FilePlus />}>
        <span>
          <strong className="font-semibold text-foreground">Writes</strong>{" "}
          <code className="font-mono text-[13px]">planning-omissions.md</code>
        </span>
      </Fact>
      {pausesChats && (
        <Fact
          icon={<TriangleAlert className="text-(--tone-warning)" />}
          className="tone-warning text-foreground"
        >
          Pauses your open chats while it runs; they stay listed.
        </Fact>
      )}
      {!pausesChats && chatName !== null && (
        <Fact
          icon={<TriangleAlert className="text-(--tone-warning)" />}
          className="tone-warning text-foreground"
        >
          <strong className="font-semibold">Ends</strong> &lsquo;
          <Untrusted text={chatName} />
          &rsquo; first, with its closing write
        </Fact>
      )}
    </ul>
  );
}
