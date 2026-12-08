import { ChevronRight } from "lucide-react";
import { memo, useId, useState, type ReactNode } from "react";

import type { TraceFinding } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ImportanceGlyph } from "@/plan/ui/glyphs";
import { plural } from "@/plan/ui/plural";

import { BlockActions } from "./findings-block-actions";
import { commonPlace, mixParts, runsLine, type Block, type BlockView } from "./findings-blocks";
import { useLedgerWrite, type FindingsContext, type Send } from "./findings-context";
import { IMPORTANCE_WORDS } from "./findings-model";
import { FindingRow } from "./findings-row";
import type { Selection } from "./findings-selection";

// One block of the page, on hairlines: its head, the group's summary and facts, its actions, then
// one row per finding with Claude's closures at the foot.

/** A group's findings under a disclosure: its button, and whether the list is shown. */
interface Disclosure {
  open: boolean;
  listId: string;
  toggle: () => void;
}

/** The block's count; a group's opens and closes the list under it. */
function Count({ block, shown }: { block: Block; shown: Disclosure }) {
  const count = plural(block.entries.length, "finding");
  if (block.kind !== "group") {
    return <span className="plan-fine findings-block__count">{count}</span>;
  }
  return (
    <div className="maps-actions findings-block__count">
      <button
        type="button"
        className="plan-fine findings-block__toggle"
        aria-expanded={shown.open}
        aria-controls={shown.listId}
        onClick={shown.toggle}
      >
        <ChevronRight aria-hidden="true" />
        {count}
      </button>
    </div>
  );
}

function Head(props: { block: Block; titleId: string; shown: Disclosure; action: ReactNode }) {
  const { block, titleId, shown, action } = props;
  return (
    <header className="findings-block__head">
      {block.kind === "group" && (
        <span className="findings-block__importance">
          <ImportanceGlyph importance={block.importance} />
          {IMPORTANCE_WORDS[block.importance]}
        </span>
      )}
      {/* Focusable from code: where focus goes when a change leaves no row. */}
      <h2 id={titleId} tabIndex={-1} className="findings-block__title">
        <Untrusted text={block.title} />
      </h2>
      <Count block={block} shown={shown} />
      {action}
    </header>
  );
}

/** The place every member names, the runs they came from, and what became of some of them. */
function Facts({ block, feature }: { block: Block; feature: string }) {
  const place = commonPlace(block.entries);
  const runs = runsLine(block.entries, feature);
  const words = [...(runs === null ? [] : [runs]), ...mixParts(block.entries)];
  if (place === null && words.length === 0) return null;
  return (
    <p className="findings-block__facts">
      {place !== null && (
        <code className="findings-path">
          <Untrusted text={place} />
        </code>
      )}
      {words.map((word) => (
        <span key={word}>
          <Untrusted text={word} />
        </span>
      ))}
    </p>
  );
}

function About({ block, feature }: { block: Block; feature: string }) {
  if (block.kind !== "group") {
    return block.kind === "unsorted" ? (
      <p className="findings-block__facts">Claude has not sorted these yet.</p>
    ) : null;
  }
  return (
    <>
      {block.group.summary !== "" && (
        <p className="findings-block__summary">
          <Untrusted text={block.group.summary} />
        </p>
      )}
      <Facts block={block} feature={feature} />
    </>
  );
}

interface BlockProps {
  ctx: FindingsContext;
  view: BlockView;
  has: Selection["has"];
  onTick: Selection["set"];
  /** A control for the head. `sameBlock` ignores it, so it may depend on `ctx` alone. */
  action?: ReactNode;
}

function Rows(
  props: Omit<BlockProps, "view" | "action"> & {
    entries: TraceFinding[];
    send: Send;
    labelledBy: string;
  },
) {
  const { entries, labelledBy, has, ...row } = props;
  return (
    <ul className="findings-rows" aria-labelledby={labelledBy}>
      {entries.map((entry) => (
        <FindingRow key={entry.finding.id} entry={entry} checked={has(entry.finding.id)} {...row} />
      ))}
    </ul>
  );
}

/** `has` is new on every tick, so a block compares what it answers for the block's own rows. */
function sameBlock(held: BlockProps, next: BlockProps): boolean {
  const { rows, claude } = next.view;
  return (
    held.ctx === next.ctx &&
    held.view === next.view &&
    held.onTick === next.onTick &&
    [...rows, ...claude].every(({ finding }) => held.has(finding.id) === next.has(finding.id))
  );
}

export const FindingBlock = memo(function FindingBlock(props: BlockProps) {
  const { ctx, view, has, onTick, action } = props;
  const { block, rows, claude } = view;
  const titleId = useId();
  const claudeId = useId();
  const listId = useId();
  const [open, setOpen] = useState(true);
  const { failure, send } = useLedgerWrite(ctx.feature, ctx.ledger.refresh);
  const shared = { ctx, has, onTick, send };
  return (
    <section className="findings-block" aria-labelledby={titleId}>
      <Head
        block={block}
        titleId={titleId}
        shown={{ open, listId, toggle: () => setOpen((was) => !was) }}
        action={action}
      />
      <About block={block} feature={ctx.feature} />
      <BlockActions ctx={ctx} block={block} send={send} />
      <div role="status" className="findings-failure">
        {failure !== null && <Untrusted text={failure} />}
      </div>
      <div id={listId} hidden={!open}>
        {rows.length > 0 && <Rows {...shared} entries={rows} labelledBy={titleId} />}
        {claude.length > 0 && (
          <div className="findings-claude">
            <h3 id={claudeId} className="findings-claude__label">
              Closed by Claude
            </h3>
            <Rows {...shared} entries={claude} labelledBy={claudeId} />
          </div>
        )}
      </div>
    </section>
  );
}, sameBlock);
