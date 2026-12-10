import { useAtomValue, useStore } from "jotai/react";
import { useState, type ReactNode } from "react";
import { Link, useLocation, useNavigate } from "react-router";

import type { Item, Turn } from "@/plan/api/schema-chat";
import type { TreeEntry } from "@/plan/api/schema-files";
import { forgetPreview, uploadStatusAtom } from "@/plan/attachments/intake";
import {
  pendingAttachmentsAtom,
  type AttachmentDraft,
  type ChatAttachment,
} from "@/plan/attachments";
import { isDocumentDraft } from "@/plan/attachments/types";
import { openDiff } from "@/plan/diff/open-diff";
import { toAddress } from "@/plan/files/address";
import { treeAtom } from "@/plan/files/atoms";
import { inKnowledge } from "@/plan/files/docs-root";
import { hashesAtom } from "@/plan/review/live";
import { Chip } from "./chip";
import { chipLabel, chipSource, summaryIdOf, type LabelInput } from "./chip-label";
import { toAttachmentInput } from "./commands";
import { asDelivered } from "./composer-hooks";
import { ErrorLine } from "./error-line";
import { FileChip } from "./file-chip";
import { usePendingDraft } from "./pending-draft";
import { usePlanFeature } from "./turn-footer-plans";
import { summaryLink } from "./turn-footer-rebuilt";
import { useTurnSections } from "./use-turn-sections";
import { Untrusted } from "./visible-controls";

export { Chip, chipLabel, chipSource, summaryIdOf };

function lockedPath(path: string, entries: TreeEntry[]): boolean {
  return entries.some(
    (entry) => (entry.path === path && entry.locked) || lockedPath(path, entry.children),
  );
}

export function useOpenChip() {
  const navigate = useNavigate();
  const location = useLocation();
  const planFeature = usePlanFeature();
  return (a: LabelInput): (() => void) | null => {
    // A findings chip names ids, not a document to open.
    if (a.kind === "findings") return null;
    if (a.kind === "summary") {
      const href = summaryLink(summaryIdOf(a.path), planFeature, a.summary_sentence);
      return href === null
        ? null
        : () => {
            void navigate(href);
          };
    }
    return () => {
      void navigate(toAddress(a.path, a.anchor), { state: { returnTo: location.pathname } });
    };
  };
}

// Content keys survive removal of an earlier chip; an occurrence counter separates duplicates.
function chipKeys(drafts: ChatAttachment[]): string[] {
  const seen = new Map<string, number>();
  return drafts.map((draft) => {
    // The quote can be large; its length plus the identity fields is enough with the counter.
    const base = isDocumentDraft(draft)
      ? JSON.stringify({ ...draft, text: draft.text.length })
      : JSON.stringify(draft);
    const occurrence = seen.get(base) ?? 0;
    seen.set(base, occurrence + 1);
    return `${occurrence}:${base}`;
  });
}

function PendingChip({ draft, onRemove }: { draft: ChatAttachment; onRemove: () => void }) {
  if (draft.kind === "file") return <FileChip file={draft} onRemove={onRemove} />;
  if (draft.kind === "findings") {
    return (
      <Chip
        attachment={asDelivered(toAttachmentInput(draft))}
        quote=""
        locked={false}
        changed={false}
        onOpen={null}
        onRemove={onRemove}
      />
    );
  }
  return <PendingDocumentChip draft={draft} onRemove={onRemove} />;
}

function PendingDocumentChip({
  draft,
  onRemove,
}: {
  draft: AttachmentDraft;
  onRemove: () => void;
}) {
  const hashes = useAtomValue(hashesAtom);
  const tree = useAtomValue(treeAtom);
  const open = useOpenChip();
  const a = toAttachmentInput(draft);
  const hash = hashes?.docs[a.path];
  const locked = inKnowledge(a.path) || lockedPath(a.path, tree ? Object.values(tree).flat() : []);
  return (
    <Chip
      attachment={a}
      quote={draft.text}
      locked={locked}
      changed={draft.hash !== null && hash !== undefined && draft.hash !== hash}
      onOpen={open(a)}
      onRemove={onRemove}
    >
      {draft.kind === "source" && draft.thread !== undefined && (
        <span className="chat-chip-note">Comment thread</span>
      )}
    </Chip>
  );
}

/** Uploads under way and the files that were refused, each reason through Untrusted. */
function UploadNotes() {
  const { busy, problems } = useAtomValue(uploadStatusAtom);
  return (
    <>
      {busy > 0 && (
        <p role="status" className="chat-chip-status">
          {/* Words only: the transcript is where the chat's work shows. */}
          Uploading {busy === 1 ? "a file" : `${busy} files`}…
        </p>
      )}
      {problems.map((problem, index) => (
        <p key={index} role="alert" className="chat-chip-status" data-tone="error">
          <Untrusted text={problem} />
        </p>
      ))}
    </>
  );
}

function MoreButton({
  expanded,
  onClick,
  children,
}: {
  expanded: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className="chat-link-button chat-chip-more"
      aria-expanded={expanded}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

/** A draft's chips, with the note about its limit and the uploads under way. */
export function ChipList({
  items,
  note,
  onRemove,
}: {
  items: ChatAttachment[];
  note: string | null;
  onRemove: (index: number) => void;
}) {
  const upload = useAtomValue(uploadStatusAtom);
  const [expanded, setExpanded] = useState(false);
  const count = !expanded && items.length > 4 ? 3 : items.length;
  const keys = chipKeys(items);
  if (!items.length && !note && upload.busy === 0 && upload.problems.length === 0) return null;
  return (
    <div role="group" aria-label="Pending attachments">
      <div className="chat-chip-list">
        {items.slice(0, count).map((draft, index) => (
          <PendingChip
            key={keys[index]}
            draft={draft}
            onRemove={() => {
              if (draft.kind === "file") forgetPreview(draft.id);
              onRemove(index);
            }}
          />
        ))}
        {count < items.length && (
          <MoreButton expanded={false} onClick={() => setExpanded(true)}>
            +{items.length - count} more
          </MoreButton>
        )}
      </div>
      {expanded && items.length > 4 && (
        <MoreButton expanded onClick={() => setExpanded(false)}>
          Show fewer attachments
        </MoreButton>
      )}
      {note && (
        <p role="status" className="chat-chip-status">
          {note}
        </p>
      )}
      <UploadNotes />
    </div>
  );
}

/** The session composer's chips: its pending list, kept the same as its saved draft's. */
export function PendingChips() {
  const note = usePendingDraft();
  const pending = useAtomValue(pendingAttachmentsAtom);
  const store = useStore();
  return (
    <ChipList
      items={pending}
      note={note}
      onRemove={(index) =>
        store.set(pendingAttachmentsAtom, (all) => all.filter((_, at) => at !== index))
      }
    />
  );
}

export function SentChips({ item, turn }: { item: Extract<Item, { type: "user" }>; turn: Turn }) {
  const { result, session } = useTurnSections(turn);
  const open = useOpenChip();
  if (!item.attachments.length) return null;
  return (
    <div role="group" aria-label="Sent attachments" className="chat-chips">
      {item.attachments.map((a, index) => {
        if (a.kind === "file" && a.file) return <FileChip key={index} file={a.file} />;
        const changed = result?.files?.some(
          (file) => file.path === a.path && (a.anchor === null || file.anchors.includes(a.anchor)),
        );
        const href =
          openDiff("turn", a.path, `${session}/${turn.id}`) +
          (a.anchor ? `#${encodeURIComponent(a.anchor)}` : "");
        return (
          <Chip
            key={index}
            attachment={a}
            quote={a.quote}
            changed={a.changed_since_selected}
            locked={a.locked !== null}
            onOpen={open(a)}
          >
            {result?.files &&
              a.kind !== "findings" &&
              (changed ? (
                <Link to={href} className="chat-chip-note chat-link-button">
                  △ changed in this turn
                </Link>
              ) : (
                <span className="chat-chip-state">unchanged</span>
              ))}
          </Chip>
        );
      })}
      {!turn.open && !result && (
        <p role="status" className="chat-chip-status">
          Checking attached passages…
        </p>
      )}
      {result?.error && <ErrorLine role="status" text={result.error} />}
    </div>
  );
}
