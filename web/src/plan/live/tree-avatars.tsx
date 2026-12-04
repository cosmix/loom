import { useAtomValue } from "jotai/react";

import { visibleControls } from "@/plan/chat/visible-controls";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { docRel } from "@/plan/files/address";
import { serverInfoAtom } from "@/plan/state/atoms";

import { presenceByFeatureAtom } from "./presence-atoms";
import { PresenceAvatar } from "./presence-bar";
import { presenceName } from "./presence-card";

const MAX_VISIBLE = 3;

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
    <span className="live-tree-avatars" role="img" aria-label={`Here: ${names}`} title={names}>
      {entries.slice(0, MAX_VISIBLE).map((entry) => (
        <span
          key={entry.person}
          className="live-presence-portrait"
          data-away={entry.away || undefined}
        >
          <PresenceAvatar
            feature={feature}
            personId={entry.claude ? "" : entry.person}
            name={presenceName(entry)}
            avatar={entry.avatar}
            size={16}
          />
        </span>
      ))}
      {remaining > 0 && <span aria-hidden="true">+{remaining}</span>}
    </span>
  );
}
