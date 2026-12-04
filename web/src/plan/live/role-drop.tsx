import { useAtomValue } from "jotai/react";
import { useEffect, useRef, useState, type JSX, type ReactNode, type RefObject } from "react";

import type { DocView } from "@/plan/api/schema-files";
import { treeAtom } from "@/plan/files/atoms";
import { PlanView } from "@/plan/files/plan/plan-view";
import { planRecordOffset, planSourceTail } from "@/plan/files/plan/source-offset";
import { useDocMarkdownProps } from "@/plan/files/use-doc-markdown";
import { Markdown } from "@/plan/markdown";
import { canEditRole, type FeatureRole } from "@/plan/members/role-atoms";
import { planSocketAtom } from "@/plan/state/atoms";
import { useCoverLookup } from "@/plan/trace/cover-lookup";

import { useLiveText } from "./use-live-text";

function useRoleDrop(feature: string) {
  const socket = useAtomValue(planSocketAtom);
  const [role, setRole] = useState<FeatureRole | null>(null);
  useEffect(
    () =>
      socket?.subscribe("live", (message) => {
        if (message.event !== "role_changed" || message.feature !== feature) return;
        if (!canEditRole(message.role)) setRole(message.role);
      }),
    [socket, feature],
  );
  return role;
}

function RenderedDocument({
  doc,
  root,
}: {
  doc: DocView;
  root: RefObject<HTMLDivElement | null>;
}): JSX.Element {
  const tree = useAtomValue(treeAtom);
  const links = useDocMarkdownProps(doc, tree);
  const covers = useCoverLookup(doc);
  return (
    <div
      ref={root}
      data-doc-container
      data-src-tail={planSourceTail(doc)}
      className="min-w-0 px-6 pb-4"
    >
      {doc.plan ? (
        <PlanView doc={doc} />
      ) : (
        <Markdown
          source={doc.text}
          path={doc.path}
          sections={doc.sections}
          suppressTitle={doc.title}
          covers={covers}
          {...links}
        />
      )}
    </div>
  );
}

/** Replaces the hosted editor with the document and keeps the notice region mounted. */
export function RoleDrop({ doc, children }: { doc: DocView; children: ReactNode }): JSX.Element {
  const role = useRoleDrop(doc.feature ?? "");
  const root = useRef<HTMLDivElement>(null);
  const live = useLiveText(role ? doc : null, root, planRecordOffset);
  return (
    <>
      <p role="status" className="px-4 py-1 text-[13px] text-muted-foreground empty:sr-only">
        {role && `Your role in this feature changed to ${role}`}
      </p>
      {role ? <RenderedDocument doc={live ?? doc} root={root} /> : children}
    </>
  );
}
