import { atom } from "jotai";

import type { SessionView } from "@/plan/api/schema-chat";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { featuresAtom, serverInfoAtom, standaloneAtom } from "@/plan/state/atoms";
import { roomAudienceAtom } from "./room-audience";
import { sessionSnapshotsAtom } from "./room-model";
import { screenAtom, type Screen } from "./screen";
import { shownSessionAtom } from "./shown-session";

const NO_OWNER: Screen = { feature: null, plan: null };
const PLAN_FILE = /^(?:(?:IN_PROGRESS|DONE|RETIRED)-)?PLAN-(.+)\.md$/;

/** The feature whose `/f/:feature/*` route is showing, for the tab title; null on any other route. */
export const tabFeatureAtom = atom<string | null>(null);

function planSlug(path: string): string | null {
  return PLAN_FILE.exec(path.split("/").pop() ?? "")?.[1] ?? null;
}

/** The owner of a document, from its path under the docs root (`planning/kinds.rs` lays them out). */
function screenOfDoc([root, ...rest]: string[]): Screen {
  if (root === "product") return rest.length > 1 ? { feature: rest[0], plan: null } : NO_OWNER;
  if (root !== "plans" || rest.length === 0) return NO_OWNER;
  const archived = rest[0] === "archive";
  const home = archived ? rest.slice(1) : rest;
  if (home.length === 1) return { feature: null, plan: planSlug(home[0]) };
  // A standalone plan's bundle is named by its slug; `archive` and `briefs` are never features.
  if (home[0] === "briefs") return home.length > 2 ? { feature: null, plan: home[1] } : NO_OWNER;
  return archived ? NO_OWNER : { feature: rest[0], plan: null };
}

export function screenOfPath(pathname: string): Screen {
  let segments: string[];
  try {
    segments = pathname.split("/").filter(Boolean).map(decodeURIComponent);
  } catch {
    return NO_OWNER;
  }
  const [route, name = null, ...rest] = segments;
  if (route === "f") return { feature: name, plan: null };
  if (route === "plans") return { feature: null, plan: name };
  if (route === "files" && name !== null) return screenOfDoc([name, ...rest]);
  return NO_OWNER;
}

/** What a chat started from this screen belongs to. */
export type StartOwner = { feature: string | undefined; plan: string | undefined };

/**
 * The screen's owner as a start may name it. The route's name is unchecked (`/f/<anything>`) and
 * the server refuses a start for a name it does not know, so only a listed name is sent.
 */
export const startOwnerAtom = atom<StartOwner>((get) => {
  const screen = get(screenAtom);
  return {
    feature: get(featuresAtom).find((item) => item.feature === screen?.feature)?.feature,
    plan: get(standaloneAtom).find((item) => item.slug === screen?.plan)?.slug,
  };
});

/** Without creation access, a new chat needs a target the person can edit. */
export const canStartChatHereAtom = atom((get) => {
  const hosted = get(serverInfoAtom)?.hosted;
  if (!hosted) return true;
  const { feature, plan } = get(startOwnerAtom);
  if (get(screenAtom)?.feature != null) {
    return feature !== undefined && canEditRole(get(roleForFeatureAtom)(feature));
  }
  return hosted.may_create || (plan !== undefined && canEditRole(get(roleForFeatureAtom)(null)));
});

/** Where a session belongs: the place its notice links to and its title in the window title. */
export type SessionHome = {
  feature: string | null;
  plan: string | null;
  title: string;
  href: string;
};

type Standalone = ReadonlyArray<{ slug: string; title: string }>;

/**
 * The feature or standalone plan a session belongs to. Null for a chat started with neither (a
 * kickoff before its confirmation, a New chat off those routes): it belongs to the whole project,
 * so it stays on every screen.
 */
function homeOf(session: SessionView, standalone: Standalone): SessionHome | null {
  if (session.feature !== null) {
    const { feature } = session;
    return { feature, plan: null, title: feature, href: `/f/${encodeURIComponent(feature)}` };
  }
  const { plan } = session;
  if (plan === null) return null;
  const title = standalone.find((item) => item.slug === plan)?.title ?? plan;
  return { feature: null, plan, title, href: `/plans/${encodeURIComponent(plan)}` };
}

/** Whether `screen` shows a session of `home`: its feature's routes and documents, or its plan's. */
function isShownOn(home: SessionHome | null, screen: Screen | null): boolean {
  if (home === null || screen === null) return true;
  return home.feature !== null ? screen.feature === home.feature : screen.plan === home.plan;
}

export const sessionHomeAtom = atom<SessionHome | null>((get) => {
  const session = get(shownSessionAtom);
  return session ? homeOf(session, get(standaloneAtom)) : null;
});

/**
 * Whether the panel here is this screen's own. With a session to show, its home decides. With
 * none, a feature's screen draws that feature's chats, and any other screen is taken by the way to
 * a session that is open elsewhere: it has no composer then.
 */
export const sessionHereAtom = atom((get) => {
  if (get(shownSessionAtom)) return isShownOn(get(sessionHomeAtom), get(screenAtom));
  return get(screenAtom)?.feature != null || get(elsewhereSessionAtom) === null;
});

export function isActiveSession(session: SessionView | null): session is SessionView {
  return session !== null && session.state !== "ended" && session.state !== "failed";
}

/**
 * The live session that is no room and whose home is another screen. A solo planner runs one such
 * session at a time, so a start of one from here cannot succeed. A hosted planner has no such
 * limit, so it is always null there. A concluded session is not open, so it is never elsewhere.
 */
export const elsewhereSessionAtom = atom<SessionHome | null>((get) => {
  if (get(roomAudienceAtom) === "people") return null;
  const screen = get(screenAtom);
  for (const { session } of get(sessionSnapshotsAtom).values()) {
    if (!isActiveSession(session)) continue;
    const home = homeOf(session, get(standaloneAtom));
    if (!isShownOn(home, screen)) return home;
  }
  return null;
});

/** The session the panel presents here; a session that belongs elsewhere reads as no session. */
export const panelSessionAtom = atom((get) =>
  get(sessionHereAtom) ? get(shownSessionAtom) : null,
);
