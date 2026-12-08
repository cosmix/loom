import type { DraftTeamView, TeammateStatus } from "@/plan/api/schema-kickoff";

/** The one vocabulary every surface uses for a document of a team run. */
export type TeamDocState = "Drafting" | "Queued" | "Drafted";

export interface TeamDocument {
  path: string;
  state: TeamDocState;
  /** The teammate that has written to the document; null while no teammate has touched it. */
  owner: string | null;
}

/**
 * The server lists a teammate's documents in the order it first wrote to them, so a document no
 * teammate lists is queued, and one before the teammate's current document is drafted.
 */
export function documentState(path: string, teammate: TeammateStatus | undefined): TeamDocState {
  if (!teammate) return "Queued";
  if (teammate.state === "working" && teammate.current === path) return "Drafting";
  if (teammate.state === "idle" && teammate.current === null) return "Drafted";
  const currentIndex =
    teammate.current === null ? -1 : teammate.documents.indexOf(teammate.current);
  return teammate.documents.indexOf(path) < currentIndex ? "Drafted" : "Queued";
}

/** One document of the run, or null when the run does not cover `path`. */
export function teamDocument(team: DraftTeamView, path: string): TeamDocument | null {
  const teammate = team.teammates.find((candidate) => candidate.documents.includes(path));
  if (!teammate && !team.documents.includes(path)) return null;
  return {
    path,
    state: documentState(path, teammate),
    owner: teammate?.name ?? null,
  };
}

/**
 * Every queued document drafted: the lead session lives on, but the team has nothing to stop. A
 * run with no teammates reports no team at all.
 */
export function teamFinished(team: DraftTeamView): boolean {
  return (
    team.documents.length > 0 &&
    team.documents.every((path) => teamDocument(team, path)?.state === "Drafted")
  );
}
