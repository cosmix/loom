import { useAtomValue } from "jotai/react";
import { lazy } from "react";

import type { DocView } from "@/plan/api/schema-files";
import { serverInfoAtom } from "@/plan/state/atoms";
import { OptionalChunk } from "@/plan/ui/optional-chunk";

import type { MarginProps } from "./hosted-margin";

import "./comment-margin.css";

// The hosted margin (threads, composer, suggestions) is a separate chunk: solo never mounts it,
// and its code kept plan.js over vite's 500 kB chunk warning. Revisit if solo gains comments.
const HostedMargin = lazy(() => import("./hosted-margin"));

function eligibleFeature(doc: DocView) {
  if (doc.feature !== null) return doc.feature;
  return doc.kind === "plan" || doc.kind === "brief" || doc.kind === "review" ? "" : null;
}

export function CommentMargin(props: MarginProps) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const feature = eligibleFeature(props.doc);
  if (!hosted || feature === null) return <>{props.children}</>;
  return (
    <OptionalChunk fallback={props.children}>
      <HostedMargin key={props.doc.path} {...props} feature={feature} />
    </OptionalChunk>
  );
}
