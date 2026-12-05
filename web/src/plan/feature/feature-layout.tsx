import { useAtomValue, useSetAtom } from "jotai/react";
import { lazy, useLayoutEffect } from "react";
import { Link, Navigate, Outlet } from "react-router";

import { FeatureComments } from "@/plan/comments/feature-comments";
import { landingPath } from "@/plan/feature/landing";
import { Spine } from "@/plan/feature/spine";
import { useFeature } from "@/plan/feature/use-feature";
import { roleFeatureAtom, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { activeFeatureAtom, serverInfoAtom } from "@/plan/state/atoms";
import { LoadState } from "@/plan/ui/load-state";
import { OptionalChunk } from "@/plan/ui/optional-chunk";

import "./feature.css";

// The commit dialog is a separate chunk, mounted only for a hosted owner: it kept plan.js over
// vite's 500 kB chunk warning. Revisit if solo gains reviews.
const CommitChangesDialog = lazy(() =>
  import("@/plan/reviews/commit-changes-dialog").then((module) => ({
    default: module.CommitChangesDialog,
  })),
);

function UnknownFeature({ name }: { name: string }) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  return (
    <LoadState
      state="not_found"
      title={hosted ? "No feature here." : "No such feature"}
      message={hosted ? undefined : name}
    >
      <Link to="/" className="underline">
        Back to home
      </Link>
    </LoadState>
  );
}

/** The index route of `/f/:feature`: the page the feature's state calls for. */
export function FeatureLanding() {
  const { checklist } = useFeature();
  if (!checklist) return <LoadState state="loading" title="Loading the feature" />;
  return <Navigate to={landingPath(checklist)} replace />;
}

/**
 * Every `/f/:feature` page: the spine beside the routed page. Until the project arrives the page
 * renders without the spine, so a concept page can start loading, and an empty slot keeps the
 * spine's column, so the page does not move when the spine joins it once the feature is known.
 */
export function FeatureLayout() {
  const { name, checklist, loaded } = useFeature();
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  const setActiveFeature = useSetAtom(activeFeatureAtom);
  const setRoleFeature = useSetAtom(roleFeatureAtom);
  const slug = checklist?.feature;

  useLayoutEffect(() => {
    setRoleFeature(slug ?? name);
    if (slug !== undefined) setActiveFeature(slug);
    return () => setRoleFeature(null);
  }, [name, slug, setActiveFeature, setRoleFeature]);

  if (loaded && !checklist) return <UnknownFeature name={name} />;
  return (
    <div className="plan-layout" data-spine="">
      {checklist ? <Spine /> : <div className="plan-layout__spine-slot" aria-hidden="true" />}
      <div className="plan-layout__page">
        {hosted && slug !== undefined && (
          <div key={slug} className="flex flex-wrap justify-end gap-2 px-(--page-gutter) py-2">
            <FeatureComments feature={slug} />
            {roleForFeature(slug) === "owner" && (
              <OptionalChunk>
                <CommitChangesDialog feature={slug} />
              </OptionalChunk>
            )}
          </div>
        )}
        <Outlet />
      </div>
    </div>
  );
}
