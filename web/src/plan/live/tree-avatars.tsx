import { useAtomValue } from "jotai/react";

import { visibleControls } from "@/plan/chat/visible-controls";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { docRel } from "@/plan/files/address";
import { serverInfoAtom } from "@/plan/state/atoms";

import { PresenceAvatar } from "./person-avatar";
import { presenceName } from "./person-place";
import { presenceByFeatureAtom } from "./presence-atoms";

const MAX_VISIBLE = 3;

/** Who is on a document, beside its row in the file tree: up to three rings, then a count. */
export function TreeAvatars({ path }: { path: string }) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const byFeature = useAtomValue(presenceByFeatureAtom);
  if (!hosted) return null;

  const feature = featureOfDocPath(path);
  if (feature === null) return null;

  const entries = byFeature
    .get(feature)
    ?.filter(({ location }) => location.kind === "document" && location.path === docRel(path));
  if (!entries?.length) return null;

  const names = entries.map((entry) => visibleControls(presenceName(entry))).join(", ");
  const remaining = entries.length - MAX_VISIBLE;
  return (
    <span className="people-tree" role="img" aria-label={`Here: ${names}`} title={names}>
      {entries.slice(0, MAX_VISIBLE).map((entry) => (
        <PresenceAvatar
          key={entry.person}
          feature={feature}
          personId={entry.claude ? "" : entry.person}
          name={presenceName(entry)}
          avatar={entry.avatar}
          size={20}
          away={entry.away}
        />
      ))}
      {remaining > 0 && (
        <span className="people-tree-more" aria-hidden="true">
          +{remaining}
        </span>
      )}
    </span>
  );
}
