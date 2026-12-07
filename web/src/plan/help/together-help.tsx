import { AtSignIcon, EyeIcon, NavigationIcon } from "lucide-react";
import type { JSX } from "react";

import { Definitions, type Definition } from "@/plan/help/definitions";
import type { PlannerHelpScene } from "@/plan/help/pinned-scene";
import { hueColour } from "@/plan/live/hue";
import { PersonTag, RingedAvatar } from "@/plan/live/person-avatar";
import { PlaceLine } from "@/plan/live/presence-card";

import "@/plan/live/people-card.css";
import "./together-help.css";

// The Working together topic: what a hosted planner adds for people who share it. The person card
// is drawn from the people UI's own parts; the chat composer, the request picker and the inbox sit
// in chunks the help must not pull into the solo planner, so their words are named in the body.

const BO = { id: "help-bo", display_name: "Bo", avatar: null } as const;

/** A person's card as the header's avatar menu draws it, with the menu's three actions. */
export function PersonCardScene(): JSX.Element {
  return (
    <div data-loom-plan inert className="together-card-scene">
      <div className="people-card" data-slot="popover-content">
        <div className="people-card-head">
          <PersonTag
            avatar={<RingedAvatar person={BO} colour={hueColour({ hue: 120 })} size={44} />}
            name="Bo"
          >
            <span className="people-facts">
              <span>Editor</span>
            </span>
          </PersonTag>
          <PlaceLine place={{ kind: "document", doing: "Reading", title: "Section 04: Trips" }} />
        </div>
        <div className="people-card-rule" />
        <div className="people-card-item" data-action="go-to">
          <NavigationIcon aria-hidden="true" />
          Go to
        </div>
        <div className="people-card-item" data-action="follow">
          <EyeIcon aria-hidden="true" />
          Follow
        </div>
        <div className="people-card-item" data-action="mention">
          <AtSignIcon aria-hidden="true" />
          Mention in chat
        </div>
      </div>
    </div>
  );
}

export const TOGETHER_SCENES: readonly PlannerHelpScene[] = [
  {
    title: "A person's card",
    Scene: PersonCardScene,
    fit: true,
    notes: [
      {
        target: ".people-card-head",
        text: "Press a person's avatar in the header to see their colour, role and where they are.",
      },
      {
        target: '[data-action="go-to"]',
        text: "Go to opens the page they are on.",
      },
      {
        target: '[data-action="follow"]',
        text: "Follow keeps your view on theirs until you press Stop, press Esc, type or scroll.",
      },
      {
        target: '[data-action="mention"]',
        text: "Mention in chat starts a chat message to them, which lands in their inbox.",
      },
    ],
  },
];

const PEOPLE: readonly Definition[] = [
  [
    "Nickname",
    "On an open planner you choose a nickname the first time, and everyone with the link sees you by it. Nicknames are unique here: a name someone else holds gets the next free number, and the dialog shows it before you save (Dana becomes Dana 2). Change nickname in your avatar's menu renames you.",
  ],
  [
    "Colours",
    "Each person on a feature has a colour, drawn as a ring around their avatar. It colours their pointer and the banner you see while following them.",
  ],
  [
    "Who is here",
    "The header shows the people on the feature you are in; the +N button lists everyone. An eye with a few faces beside them means people follow you; hover it for their names.",
  ],
  ["Away", "A dashed ring means the person has stepped away."],
];

const POINTERS: readonly Definition[] = [
  [
    "Share my pointer",
    "People on the same document see where you point, under your name and colour. It hides when your pointer leaves the document.",
  ],
  [
    "Show others' pointers",
    "Turns the pointers you see on or off in this browser. Both switches sit under Pointers in your avatar's menu, with their state shown.",
  ],
  [
    "Following",
    "Follow shows what someone sees: their document, scroll position and chat. Stop, Esc, typing or scrolling yourself ends it.",
  ],
  [
    "Across features",
    "When the person you follow moves to another feature, you move with them if you may see it; if not, following ends.",
  ],
];

const CHATS: readonly Definition[] = [
  [
    "Shared chats",
    "Everyone on a feature can read its chats, and commenters and above can write in them. The Chats list opens one and New chat starts one; your first message starts a chat and Claude answers it, unless it names a person with @name.",
  ],
  [
    "@claude",
    "Claude answers your messages while you are the only one writing in a chat, and a follow-up to your own request. Once someone else has written, say @claude or use a slash command to ask Claude; saying it is always allowed. The Send button reads Ask Claude whenever Claude will answer, and a message that names a person with @name is for the people.",
  ],
  [
    "@name",
    "Writing @ and a name brings that person in: the message lands in their inbox. Mention in chat does the same from their card.",
  ],
  [
    "Attach",
    "Attach opens Upload from your computer and Attach a project document. You can also drop or paste a file onto the box; everyone in the chat can open it.",
  ],
];

const REVIEWS: readonly Definition[] = [
  [
    "Comments",
    "Write @name in a comment to notify someone. A reply to your comment reaches your inbox.",
  ],
  [
    "Request review",
    "An owner's button in the heading of a document that can be settled. It lists the people who have opened this planner; pick reviewers, add a note and send.",
  ],
  [
    "Answering",
    "A reviewer finds the request in their inbox and answers it with Approve or Request changes on the document.",
  ],
  [
    "Inbox",
    "The Inbox button in the header lists mentions, replies, review requests and answers, Claude prompts waiting for you and role changes.",
  ],
];

const ACCESS: readonly Definition[] = [
  [
    "History",
    "The History button in a document's heading lists its versions and who made them. Tick two to Compare them, or restore one if you may edit.",
  ],
  [
    "Roles",
    "A viewer reads, a commenter comments and joins chats that are already open, an editor edits and starts chats, and an owner can do all of it.",
  ],
  [
    "Open planners",
    "On an open planner everyone is an owner. On a signed-in planner the Roles button in the header lists who has which role.",
  ],
  [
    "Web fetches",
    "Whoever runs the planner chooses when sessions may fetch a web page. Settings > Web fetches shows the choice and the commands that change it.",
  ],
];

export function TogetherHelp(): JSX.Element {
  return (
    <div className="space-y-8 font-sans">
      <Definitions title="People" items={PEOPLE} />
      <Definitions title="Pointers and following" items={POINTERS} />
      <Definitions title="Chats and files" items={CHATS} />
      <Definitions title="Comments, reviews and the inbox" items={REVIEWS} />
      <Definitions title="Versions, roles and limits" items={ACCESS} />
    </div>
  );
}

export const TOGETHER_TIPS: readonly string[] = [
  "Turn Share my pointer off when you do not want to be watched; the switch shows its state without opening Settings.",
  "An empty inbox lists what arrives there and how to reach someone else with @name; an owner can also request a review.",
];
