import { useAtomValue, useSetAtom, useStore } from "jotai/react";
import {
  History,
  Lock,
  MessageSquarePlus,
  Pencil,
  ShieldAlert,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";
import { lazy, useLayoutEffect, useState, type JSX } from "react";
import { Link, useSearchParams } from "react-router";

import { useNow } from "@/components/hooks/use-now";
import { pageHref } from "@/plan/api/page-key";
import type { ConceptPage } from "@/plan/api/schema-concept";
import type { DocView, EntryKind, PlanView, ValidationView } from "@/plan/api/schema-files";
import { docAttachment } from "@/plan/attachments";
import { attachTargetAtom, attachTo } from "@/plan/chat/attach-target";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { elsewhereRefusal } from "@/plan/chat/offer-flow";
import { usePressureRun } from "@/plan/chat/pressure/use-pressure";
import { elsewhereSessionAtom } from "@/plan/chat/session-home";
import { revealChat } from "@/plan/chat/sheet-state";
import { CommentCount } from "@/plan/comments/comment-count";
import { IsolatedSentence } from "@/plan/concept/sentence-text";
import { openDiff } from "@/plan/diff/open-diff";
import { sourceHref } from "@/plan/feature/source-href";
import type { DocumentHistory } from "@/plan/history/document-history";
import { canEditRoleAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { canAuthorAtom, serverInfoAtom } from "@/plan/state/atoms";
import { docOfPath } from "@/plan/trace/model";
import { useTrace } from "@/plan/trace/state";
import {
  DocHeading,
  HEADING_BUTTON,
  type HeadingChip,
  type HeadingCrumb,
  ToolbarGroup,
} from "@/plan/ui/doc-heading";
import type { DocKind } from "@/plan/ui/glyphs";
import { plural } from "@/plan/ui/plural";
import { OptionalChunk } from "@/plan/ui/optional-chunk";
import type { Store } from "@/state/store";

import { repoRel, toAddress } from "./address";
import {
  changedChip,
  featureCrumb,
  planStateChip,
  pressureChip,
  sectionLabel,
  sectionNumberLabel,
  useFeatureFacts,
} from "./heading-parts";
import { LockNotice } from "./lock-notice";
import { ValidationList, warningCount } from "./plan/validation-list";
import { hasSummary, stemOf, summaryPageKey, useDocChips, useSummaryPage } from "./section-chips";

// The review summary and its panel are a separate chunk, mounted only for a hosted settleable
// document: they kept plan.js over vite's 500 kB chunk warning. Revisit if solo gains reviews.
const ReviewSummary = lazy(() =>
  import("@/plan/reviews/review-summary").then((module) => ({ default: module.ReviewSummary })),
);

function docKind(kind: EntryKind): DocKind | null {
  switch (kind) {
    case "vision":
    case "section":
    case "note":
    case "metaplan":
    case "plan":
    case "brief":
    case "knowledge":
    case "review":
      return kind;
    default:
      return null;
  }
}

const AREAS: Partial<Record<EntryKind, string>> = {
  plan: "Plans",
  vision: "Product spec",
  section: "Product spec",
  note: "Product spec",
  metaplan: "Plans",
  knowledge: "Knowledge",
  brief: "Briefs",
};

/** A plan's crumb is its slug in mono, a section's reads "Section 05 of 12". */
function documentCrumb(doc: DocView, sections: number | null): HeadingCrumb {
  if (doc.plan !== null) return { label: doc.plan.slug, mono: true };
  const stem = stemOf(doc.path);
  const section = doc.kind === "section" && stem ? sectionLabel(stem, sections) : null;
  // The crumb is plain text, so the title's code-span backticks go.
  return { label: section ?? doc.title.replaceAll("`", "") };
}

/** The Summary view's address, null while the document has no summary page to open. */
function summaryTarget(key: string | null, page: ConceptPage | null): string | null {
  return key !== null && hasSummary(page) ? pageHref(key) : null;
}

function validationChip(validation: ValidationView, open: boolean, toggle: () => void) {
  const warnings = plural(warningCount(validation), "warning");
  const errors = validation.errors.length;
  const Glyph = errors === 0 ? ShieldCheck : ShieldAlert;
  return {
    key: "validation",
    label: errors === 0 ? `Valid · ${warnings}` : `${plural(errors, "error")}, ${warnings}`,
    icon: <Glyph />,
    tone: errors > 0 ? "danger" : warningCount(validation) > 0 ? "warning" : "ok",
    onClick: toggle,
    pressed: open,
  } satisfies HeadingChip;
}

function implementsChip(plan: PlanView): HeadingChip[] {
  if (plan.implements.length === 0) return [];
  return [
    {
      key: "implements",
      label: "Implements",
      links: plan.implements.map((link) => ({
        label: sectionNumberLabel(link.number),
        ...(link.path === null
          ? { title: "not found", description: "not found" }
          : { to: toAddress(link.path) }),
      })),
    },
  ];
}

function planChips(
  plan: PlanView,
  path: string,
  now: number,
  active: boolean,
  open: boolean,
  toggle: () => void,
): HeadingChip[] {
  return [
    planStateChip(plan.state),
    pressureChip(plan.pressure_date, active, plan.state === "written" ? path : null),
    ...implementsChip(plan),
    ...(plan.validation === null ? [] : [validationChip(plan.validation, open, toggle)]),
    ...(plan.last_change === null ? [] : [changedChip(plan.last_change, now)]),
  ];
}

const LOCK_TITLES: Record<NonNullable<DocView["lock"]>["reason"], string> = {
  running: "Read-only while running",
  done: "Read-only: this plan is done",
  archive: "Read-only: archived",
  brief_of_locked_plan: "Read-only: its plan is locked",
  knowledge: "Read-only: knowledge is kept by loom",
  summaries: "Read-only: written by the summary builder",
};

function EditAction({ doc, hidden }: { doc: DocView; hidden: boolean }): JSX.Element | null {
  const canAuthor = useAtomValue(canAuthorAtom);
  const [params] = useSearchParams();
  if (doc.lock !== null) {
    return (
      <button
        type="button"
        {...HEADING_BUTTON}
        aria-disabled="true"
        title={LOCK_TITLES[doc.lock.reason]}
      >
        <Lock aria-hidden="true" />
        Edit
      </button>
    );
  }
  if (!doc.editable || !canAuthor || params.get("edit") === "1" || hidden) return null;
  return (
    <Link to={`${toAddress(doc.path)}?edit=1`} {...HEADING_BUTTON}>
      <Pencil aria-hidden="true" />
      Edit
    </Link>
  );
}

function discussDoc(store: Store, doc: DocView): void {
  revealChat(store);
  // A feature's chat takes the chip wherever another session is. Else it goes to the session
  // composer, which a session open on another screen takes away: say why nothing happened.
  const target = store.get(attachTargetAtom);
  const elsewhere = store.get(elsewhereSessionAtom);
  if (target === null && elsewhere) {
    store.set(offerErrorAtom, elsewhereRefusal(elsewhere));
    return;
  }
  store.set(offerErrorAtom, null);
  attachTo(store, docAttachment(doc), target);
  store.set(focusComposerAtom, true);
}

/** Whether a pressure test is running on the plan `doc` is, which hides Edit. */
export function usePressureActive(doc: DocView | null): boolean {
  const run = usePressureRun();
  return doc !== null && doc.plan !== null && run?.plan === doc.path && run.ended === null;
}

/** A disabled stand-in while a summary page's source document loads, so the row keeps its width. */
function PendingAction({ icon: Icon, label }: { icon: LucideIcon; label: string }): JSX.Element {
  return (
    <button type="button" {...HEADING_BUTTON} disabled>
      <Icon aria-hidden="true" />
      {label}
    </button>
  );
}

function CollaborationActions({ doc }: { doc: DocView | null }) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const feature = hosted ? doc?.feature : null;
  const reviewableKind = doc?.kind === "plan" || doc?.kind === "section";
  const { trace } = useTrace(reviewableKind ? (feature ?? "") : "");
  if (!doc || !feature) return null;
  const path = repoRel(doc.path);
  const settleable = reviewableKind && trace && docOfPath(trace, path)?.settleable;
  return (
    <>
      <CommentCount feature={feature} docPath={path} />
      {settleable && (
        <OptionalChunk>
          <ReviewSummary feature={feature} docPath={path} />
        </OptionalChunk>
      )}
    </>
  );
}

/** Document actions shared by file mode and summary pages. */
export function HeadingActions({
  doc,
  pressureActive,
}: {
  doc: DocView | null;
  pressureActive: boolean;
}): JSX.Element {
  return (
    <>
      <EditingActions doc={doc} pressureActive={pressureActive} />
      <CollaborationActions doc={doc} />
    </>
  );
}

function EditingActions({
  doc,
  pressureActive,
}: {
  doc: DocView | null;
  pressureActive: boolean;
}): JSX.Element | null {
  const canEdit = useAtomValue(canEditRoleAtom);
  const canAuthor = useAtomValue(canAuthorAtom);
  const store = useStore();
  if (!canEdit) return null;
  if (doc === null) {
    return canAuthor ? (
      <>
        <PendingAction icon={Pencil} label="Edit" />
        <PendingAction icon={MessageSquarePlus} label="Discuss" />
      </>
    ) : null;
  }
  return (
    <>
      <EditAction doc={doc} hidden={pressureActive} />
      {canAuthor && (
        <button type="button" {...HEADING_BUTTON} onClick={() => discussDoc(store, doc)}>
          <MessageSquarePlus aria-hidden="true" />
          Discuss
        </button>
      )}
    </>
  );
}

function HistoryAction({ history }: { history: DocumentHistory }) {
  if (!history.available) return null;
  return (
    <button
      type="button"
      {...HEADING_BUTTON}
      ref={history.trigger}
      aria-expanded={history.open}
      aria-controls={history.open ? history.id : undefined}
      onClick={history.toggle}
    >
      <History aria-hidden="true" />
      History
    </button>
  );
}

type FileHeadingProps = { doc: DocView; history?: DocumentHistory };

export function FileDocHeading({ doc, history }: FileHeadingProps): JSX.Element {
  const setRoleFeature = useSetAtom(roleFeatureAtom);
  const feature = doc.feature;
  // The Files route has no FeatureLayout. Use the document's feature for the editor and chat.
  useLayoutEffect(() => {
    setRoleFeature(feature);
    return () => setRoleFeature(null);
  }, [feature, setRoleFeature]);

  return <FileDocHeadingBody doc={doc} history={history} />;
}

function FileDocHeadingBody({ doc, history }: FileHeadingProps): JSX.Element {
  const now = useNow(60_000);
  const facts = useFeatureFacts(doc.feature);
  const summaryPage = useSummaryPage(summaryPageKey(doc));
  const docChips = useDocChips(doc, now, summaryPage);
  const pressureActive = usePressureActive(doc);
  const [validationPath, setValidationPath] = useState<string | null>(null);
  const validationOpen = validationPath === doc.path;
  const chips =
    doc.plan === null
      ? docChips
      : planChips(doc.plan, doc.path, now, pressureActive, validationOpen, () =>
          setValidationPath((path) => (path === doc.path ? null : doc.path)),
        );
  const breadcrumb: HeadingCrumb[] = [
    ...(doc.feature === null ? [] : [featureCrumb(doc.feature)]),
    { label: AREAS[doc.kind] ?? "Files" },
    documentCrumb(doc, facts.sections),
  ];
  return (
    <DocHeading
      breadcrumb={breadcrumb}
      kind={docKind(doc.kind)}
      title={<IsolatedSentence text={doc.title} />}
      path={doc.path}
      changes={{ to: openDiff("head", doc.path) }}
      views={{
        current: "source",
        sourceTo: sourceHref(doc.path),
        summaryTo: summaryTarget(summaryPageKey(doc), summaryPage),
      }}
      actions={
        <ToolbarGroup>
          <HeadingActions doc={doc} pressureActive={pressureActive} />
          {history && <HistoryAction history={history} />}
        </ToolbarGroup>
      }
      chips={chips}
    >
      {doc.lock && <LockNotice notice={doc.lock.notice} />}
      {validationOpen && doc.plan?.validation && (
        <ValidationList validation={doc.plan.validation} />
      )}
    </DocHeading>
  );
}
