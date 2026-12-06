import { useAtomValue } from "jotai/react";

import { escapeRegExp } from "@/plan/markdown/context";
import { serverInfoAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";

const DEFAULT_ROOT = "doc";

/// The repository directory the server keeps its documents in. Absent until the
/// hello message arrives, so readers fall back to the default. Components that
/// render with the root call `useDocsRoot`, to re-render when hello arrives.
export function docsRoot(): string {
  return store.get(serverInfoAtom)?.docs_root ?? DEFAULT_ROOT;
}

export function useDocsRoot(): string {
  return useAtomValue(serverInfoAtom)?.docs_root ?? DEFAULT_ROOT;
}

/// The docs root as a regular expression fragment: `new RegExp(`^${docsRootPattern()}/x`)`.
export function docsRootPattern(): string {
  return escapeRegExp(docsRoot());
}

/// Whether a repository path lies under the docs root.
export function inDocsRoot(path: string): boolean {
  return path.startsWith(`${docsRoot()}/`);
}

/// Whether a repository path lies in the knowledge directory, which the planner never edits.
export function inKnowledge(path: string): boolean {
  return path.startsWith(`${docsRoot()}/loom/knowledge/`);
}
