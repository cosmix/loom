import {
  BookOpenIcon,
  CompassIcon,
  FlaskConicalIcon,
  KeyboardIcon,
  LayersIcon,
  MessagesSquareIcon,
  ScrollTextIcon,
  UsersIcon,
  type LucideIcon,
} from "lucide-react";
import type { ComponentType } from "react";

import { INSTRUMENT_GLYPHS } from "@/plan/ui/glyphs";

import { CHAT_SCENES } from "./chat-scene";
import { CHAT_TIPS } from "./chat-tips";
import { FEATURES_SCENES, FEATURES_TIPS } from "./features-scene";
import { GettingAroundScene } from "./getting-around-scene";
import { PlannerLegend } from "./legend";
import { COVERAGE_TIPS, CoverageHelp, FINDINGS_TIPS, FindingsHelp } from "./maps-help";
import type { PlannerHelpScene } from "./pinned-scene";
import { PRESSURE_SCENES, PRESSURE_TIPS } from "./pressure-scene";
import { READING_SCENES, READING_TIPS } from "./reading-scene";
import { PlannerShortcuts } from "./shortcuts";
import { TOGETHER_SCENES, TOGETHER_TIPS, TogetherHelp } from "./together-help";

export interface PlannerHelpTopic {
  id: string;
  label: string;
  description: string;
  Icon: LucideIcon;
  hue: number; // 1..8, var(--doc-N)
  intro: string;
  scenes: readonly PlannerHelpScene[];
  Body?: ComponentType;
  tips?: readonly string[];
}

export const PLANNER_HELP_TOPICS: readonly PlannerHelpTopic[] = [
  {
    id: "getting-around",
    label: "Getting around",
    description: "Find your project, a feature's documents, views and settings.",
    Icon: CompassIcon,
    hue: 1,
    intro:
      "The header shows your project and navigation controls; beside a feature's pages, the spine shows its progress.",
    scenes: [
      {
        title: "The planner header",
        Scene: GettingAroundScene,
        scale: 0.74,
        notes: [
          {
            target: ['[aria-label="Loom planner home"]', ".plan-identity"],
            text: "The Loom logo returns to the planner home, and the selector opens Home or a feature. Home opens with Start a conversation, then lists your unfinished conversations, the feature cards and the standalone plans.",
          },
          {
            target: 'nav[aria-label="Feature documents"]',
            text: "The spine has four groups: Vision, Product spec, Metaplan and Plans. Product spec ends with the Coverage well and Plans with the Findings well, the two ledgers read over the documents above them: a count, one dot per heading or finding, and a footnote naming the gaps or the review. It marks what is done, and each plan row reads Pressure-tested with a date or Not pressure-tested.",
          },
          {
            target: '[aria-label$="Waiting for you"]',
            text: "The activity pill counts what is in progress, such as a chat waiting for you, and opens the list. A roundel marks work that is running.",
          },
          {
            target: "nav.view-switch",
            text: "Open Files to browse project documents.",
          },
          {
            target: ['[aria-label="Settings"]', '[aria-label="Help"]'],
            text: "Settings changes planner preferences and appearance, and Help opens this guide with the legend and keyboard shortcuts.",
          },
        ],
      },
    ],
    tips: [
      "The spine belongs to a feature and is hidden on the project home.",
      "A feature opens on its product overview; the metaplan opens as a summary, and its Source is one click away.",
      "The footer shows the Claude and Codex limits side by side; Settings > Summaries shows the rebuild statistics.",
      'The activity pill lists a running plan, a pressure test, a Codex review or a summary rebuild, and a chat that is starting, drafting a document, needs permission or is waiting for you; a chat that is working does not appear, and the pill reads "Idle" when nothing applies.',
      "A conversation you started and did not finish waits under Unfinished on Home until you continue or delete it; one whose document is already committed no longer shows there.",
      "Standalone plans stay folded until you open them, while their count and one column of marks for each state stay in view; pressing a state opens the table filtered to it. Home shows only the plans no feature owns.",
      "Settings > Web fetches sets when a session may fetch a web page: ask every time, allow listed domains, only listed domains, always allow, or never; on a hosted planner it shows the choice read-only, with the loom config commands the operator runs to change it.",
    ],
  },
  {
    id: "reading",
    label: "Reading summaries",
    description: "Open sentences, follow marks and reach the source text.",
    Icon: ScrollTextIcon,
    hue: 2,
    intro:
      "Summaries are written in layers: open a sentence to see the sentences beneath it, and open those to reach the source passages.",
    scenes: READING_SCENES,
    tips: READING_TIPS,
  },
  {
    id: "features",
    label: "Features",
    description: "Start a feature, shape its vision and keep standalone plans.",
    Icon: LayersIcon,
    hue: 3,
    intro: "A feature groups the documents and plans for one piece of work in your project.",
    scenes: FEATURES_SCENES,
    tips: FEATURES_TIPS,
  },
  {
    id: "chat",
    label: "Chat and sessions",
    description: "Talk to a session, attach passages or files and answer permission requests.",
    Icon: MessagesSquareIcon,
    hue: 4,
    intro:
      "Sessions work on your documents while you chat; their tool use and changes appear inline. The chat panel stays beside the page on wide screens and opens from the header's Chat button on narrow ones. New chat starts nothing until you send your first message, a chat ends when you start another or leave the planner, and Stop sits beside Send while a turn runs. On a planner shared with others the chats on a feature are shared; Working together covers them.",
    scenes: CHAT_SCENES,
    tips: CHAT_TIPS,
  },
  {
    id: "together",
    label: "Working together",
    description: "Share a hosted planner: nicknames, following, shared chats and reviews.",
    Icon: UsersIcon,
    hue: 2,
    intro:
      "A hosted planner is shared with other people. Pick a nickname, see who is on a feature and in which colour, share your pointer or follow someone's view, chat with them and with Claude, ask for a review and answer from your inbox.",
    scenes: TOGETHER_SCENES,
    Body: TogetherHelp,
    tips: TOGETHER_TIPS,
  },
  {
    id: "pressure",
    label: "Pressure tests and runs",
    description: "Test a plan under pressure and follow a run step by step.",
    Icon: FlaskConicalIcon,
    hue: 5,
    intro:
      "A pressure test challenges a plan before it runs, and a run reports each step as it happens.",
    scenes: PRESSURE_SCENES,
    tips: PRESSURE_TIPS,
  },
  {
    id: "coverage",
    label: "Coverage",
    description: "See which spec headings plans cover, find the gaps and open a row to see why.",
    Icon: INSTRUMENT_GLYPHS.coverage,
    hue: 7,
    intro:
      "The Coverage page lists every heading of the spec by section, with the plans and stages that cover it. The four tiles count the rows and filter them; open a row to see why the heading exists and how it is delivered. Its well closes the spine's Product spec group: one dot per heading, grouped by section and hollow where no plan covers it, with the count and the sections that have gaps.",
    scenes: [],
    Body: CoverageHelp,
    tips: COVERAGE_TIPS,
  },
  {
    id: "findings",
    label: "Findings",
    description:
      "What reviews found: verify what is unchecked, decide, and address them in one session.",
    Icon: INSTRUMENT_GLYPHS.findings,
    hue: 3,
    intro:
      "The Findings page is the feature's ledger of what reviews found, as four lanes in the order a finding moves: To verify, Yours to decide, Addressed and Set aside. A finding counts once it quotes the text it is about and that quote is still there; repeats are marked as duplicates. Verify with Claude checks the unverified ones, and Address the findings starts one team session for the verified ones. Its well closes the spine's Plans group: one pip per finding, filled while it waits to be addressed, with the open count and the review it came from.",
    scenes: [],
    Body: FindingsHelp,
    tips: FINDINGS_TIPS,
  },
  {
    id: "legend",
    label: "Legend",
    description: "Read the marks, document glyphs and activity indicators.",
    Icon: BookOpenIcon,
    hue: 6,
    intro: "The legend names the marks, document types, states and activities used in the planner.",
    scenes: [],
    Body: PlannerLegend,
  },
  {
    id: "shortcuts",
    label: "Shortcuts",
    description: "Use the keyboard to read, navigate and open dialogs.",
    Icon: KeyboardIcon,
    hue: 8,
    intro: "These keys move through reading passages, switch views and control dialogs.",
    scenes: [],
    Body: PlannerShortcuts,
  },
];
