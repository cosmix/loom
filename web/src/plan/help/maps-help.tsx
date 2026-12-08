import { ChevronRight } from "lucide-react";
import type { JSX, ReactNode } from "react";

import { ShortcutGroups } from "@/components/help-shortcuts";
import { type Definition, Definitions } from "@/plan/help/definitions";
import { COVERAGE_SHORTCUTS, SHORTCUTS_LOOK } from "@/plan/help/shortcuts";
import { SettleMark, StateMark } from "@/plan/trace/coverage-marks";
import type { RowState } from "@/plan/trace/coverage-model";

import "@/plan/trace/maps.css";
import "@/plan/trace/trace.css";

// The help bodies of the two map pages. Coverage opens with an inert specimen drawn in the page's
// own classes (trace/maps.css), so the help shows what the page shows, then names the parts. The
// pages read the feature's trace from the server, so the specimen is fed static data rather than
// mounted from the page: a help scene never requests live data.

/** One heading row of the specimen, in the page's own markup (`trace/coverage-rows.tsx`). */
function SampleRow(props: {
  title: string;
  state: RowState;
  covered?: string;
  findings?: string;
  open?: boolean;
  children?: ReactNode;
}) {
  return (
    <li
      className="coverage-row"
      data-state={props.state}
      data-open={props.open ? "true" : undefined}
    >
      <div className="coverage-row__line">
        <button
          type="button"
          className="coverage-row__toggle"
          data-row-toggle
          aria-expanded={props.open === true}
        >
          <ChevronRight className="coverage-row__chevron" aria-hidden="true" />
          {props.title}
        </button>
        <div className="coverage-cell" data-cell="covered">
          {props.covered === undefined ? (
            <em className="coverage-nothing">Nothing yet</em>
          ) : (
            <span className="coverage-chain">{props.covered}</span>
          )}
        </div>
        <div className="coverage-cell" data-cell="findings">
          {props.findings ?? "–"}
        </div>
        <div className="coverage-cell" data-cell="state">
          <StateMark state={props.state} />
        </div>
      </div>
      {props.children}
    </li>
  );
}

function SampleTile(props: { label: string; count: number; pressed?: boolean }) {
  return (
    <button type="button" className="coverage-tile" aria-pressed={props.pressed === true}>
      <span className="coverage-tile__count">{props.count}</span>
      <span className="coverage-tile__label">{props.label}</span>
    </button>
  );
}

function SampleDetail(): JSX.Element {
  return (
    <div className="coverage-detail">
      <div className="coverage-detail__cols">
        <section className="coverage-col" data-col="why">
          <h3>Why</h3>
          <blockquote className="coverage-quote">
            <strong>Trip planning</strong> Travellers build a trip from stops and a budget.
          </blockquote>
        </section>
        <section className="coverage-col" data-col="how">
          <h3>How</h3>
          <dl className="coverage-how">
            <dt>Entry</dt>
            <dd>1. Trips</dd>
            <dt>Plan</dt>
            <dd>
              trips <span className="plan-fine coverage-plan-state">Running</span>
            </dd>
            <dt>Stage</dt>
            <dd>stops</dd>
          </dl>
        </section>
        <section className="coverage-col" data-col="findings">
          <h3>Findings</h3>
          <ul>
            <li>
              <span className="plan-fine coverage-finding-id">F-3</span> Stops have no time window
            </li>
          </ul>
        </section>
      </div>
    </div>
  );
}

/** The page with the Stops row open: the tiles, a section, and what a row opens to. */
export function CoverageSpecimen(): JSX.Element {
  return (
    <div data-loom-plan inert className="coverage">
      <div className="coverage-tiles" role="group" aria-label="Show headings">
        <SampleTile label="All headings" count={12} pressed />
        <SampleTile label="Not covered" count={3} />
        <SampleTile label="Changed since covered" count={1} />
        <SampleTile label="With open findings" count={2} />
      </div>
      <section className="coverage-section" data-written="true">
        <header className="coverage-section__head">
          <span className="coverage-section__number">04</span>
          <h2 className="coverage-section__title">Trip planning</h2>
          <SettleMark state="settled" />
          <span className="coverage-section__count">2 of 3 covered</span>
        </header>
        <div className="coverage-cols" aria-hidden="true">
          <span>Heading</span>
          <span>Covered by</span>
          <span>Findings</span>
          <span>State</span>
        </div>
        <ul className="coverage-rows">
          <SampleRow title="Creating a trip" state="built" covered="trips › creation" />
          <SampleRow title="Stops" state="changed" covered="trips › stops" findings="1 open" open>
            <SampleDetail />
          </SampleRow>
          <SampleRow title="Budget" state="uncovered" />
        </ul>
      </section>
    </div>
  );
}

const TILES: readonly Definition[] = [
  ["All headings", "Every heading of every written section; the other tiles pick rows from it."],
  ["Not covered", "Headings no entry, plan or stage names yet."],
  ["Changed since covered", "Headings whose covering plan was settled against an earlier spec."],
  ["With open findings", "Headings a finding that waits for a decision is about."],
];

const ROW_PARTS: readonly Definition[] = [
  ["Heading", "The heading's name; open the row to read why it exists and how it is delivered."],
  ["Covered by", "The plans, and the stages of a plan, that implement the heading."],
  ["Findings", "How many open findings are about the heading."],
  ["State", "Where the work stands, in words; the glyph repeats it."],
];

const STATES: readonly Definition[] = [
  ["Built", "Every plan covering the heading is done."],
  ["Planned", "A plan or a metaplan entry covers it, and the work is not finished."],
  [
    "Changed since covered",
    'A covering plan reads "Spec changed since you settled it"; the open row says so and links what changed.',
  ],
  ["Not covered", "No entry, plan or stage names the heading."],
];

const OPEN_ROW: readonly Definition[] = [
  ["Why", "The vision row the section came from, with links to it and to the section."],
  ["How", "One block per covering path: the metaplan entry, the plan and its state, the stage."],
  ["Findings", 'The open findings about the heading, or "None open."'],
];

export function CoverageHelp(): JSX.Element {
  return (
    <div className="space-y-8 font-sans">
      <CoverageSpecimen />
      <Definitions title="The tiles" items={TILES} />
      <Definitions title="A heading row" items={ROW_PARTS} />
      <Definitions title="States" items={STATES} />
      <Definitions title="An open row" items={OPEN_ROW} />
      <div className={SHORTCUTS_LOOK}>
        <ShortcutGroups groups={[COVERAGE_SHORTCUTS]} />
      </div>
    </div>
  );
}

const ARRIVALS: readonly Definition[] = [
  [
    "From a run",
    "When one of the feature's plans completes, what its reviewers flagged and nobody fixed is listed here, with its open questions. A repeat of an earlier finding is not added again.",
  ],
  [
    "Importance",
    "Important, Worth doing or Minor. Open questions and spec-conformance items arrive as Important.",
  ],
];

const SORT: readonly Definition[] = [
  [
    "Groups",
    "Claude sorts new findings in a background session. It groups related ones under a title and a summary, grades them and marks repeats as duplicates.",
  ],
  [
    "Closed by Claude",
    "A finding whose place is gone, that the tree already satisfies or that a finished plan names is closed with that citation, at the foot of its group. Reopen puts it back.",
  ],
  ["Claude's note", "A finding that needs judgement stays open, with a note of what Claude found."],
  [
    "Sort now",
    "Sorting starts when the page opens with unsorted findings, or when you press Sort now. A finished plan has the open, unpinned ones checked again.",
  ],
  [
    "plan.findings_sort",
    "This setting is auto by default; manual leaves new findings until you press Sort now, though a finished plan still starts a check. Off sorts nothing.",
  ],
  [
    "Pinned",
    "Moving or reopening a finding, or editing a group, pins it. The sort does not change what you set.",
  ],
];

const SCOPES: readonly Definition[] = [
  [
    "One finding",
    "The row has Discuss in chat, and its menu has Plan a fix, Drop and Move to group.",
  ],
  [
    "A selection",
    "Tick findings from any group, and a bar offers those four actions for up to 200 at once.",
  ],
  [
    "A group",
    "Discuss in chat, Plan a fix and Drop act on its findings that are not set aside; the last two leave out done ones. Its menu renames it or sets its importance.",
  ],
];

const ACTIONS: readonly Definition[] = [
  [
    "Discuss in chat",
    "Opens the chat with the findings attached as one chip, and sends nothing. At the top of the page it takes the open findings of the important groups.",
  ],
  [
    "Plan a fix",
    'Attaches them the same way and, in an empty message box, writes "Write a follow-up plan that fixes these." for you to send.',
  ],
  ["Drop", "Sets findings aside with an optional reason. Reopen puts one back."],
  ["Move to group", "Moves findings to another group or to a new one."],
];

const STATUSES: readonly Definition[] = [
  ["Open", "No plan or metaplan entry names it, and it is not set aside."],
  ["Planned", "A plan or a metaplan entry of the feature names it on a Resolves: line."],
  ["Done", "A completed plan names it on its Resolves: line."],
  ["Closed", "Dropped, closed with a citation or a reason, or a duplicate; the row says which."],
];

export function FindingsHelp(): JSX.Element {
  return (
    <div className="space-y-8 font-sans">
      <Definitions title="What lands here" items={ARRIVALS} />
      <Definitions title="Sorting" items={SORT} />
      <Definitions title="What you can act on" items={SCOPES} />
      <Definitions title="Actions" items={ACTIONS} />
      <Definitions title="The tiles" items={STATUSES} />
    </div>
  );
}

export const COVERAGE_TIPS: readonly string[] = [
  "A tile counts the whole feature and shows only its own rows when pressed.",
  "A heading under Not covered is a gap: write or extend a plan that names it.",
  "Open a row to read why the heading exists and how it is delivered, then follow its links.",
];

export const FINDINGS_TIPS: readonly string[] = [
  "The chat says what each finding amounts to before you choose a follow-up plan, a spec change or a drop.",
  "A link from a Coverage row opens this page on that finding.",
  "A hosted chat cannot change the list, so drop or reopen findings on this page.",
];
