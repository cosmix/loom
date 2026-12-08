import { useStore } from "jotai/react";
import { ChevronRight, Ellipsis } from "lucide-react";
import { DropdownMenu } from "radix-ui";

import type { TraceFinding } from "@/plan/api/schema-trace";
import { discussFindings, PLAN_A_FIX_TEXT, scopeLabel } from "@/plan/findings-chat/discuss";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { setFindingStatus, type MoveTarget } from "./findings-actions";
import { sendMove, type FindingsContext, type Send } from "./findings-context";
import { ActionMenu, MoveItems, type HandOff } from "./findings-menu";
import { tileOf } from "./findings-blocks";

// One row's actions: Discuss in chat, Reopen for a set-aside entry, and the menu with Plan a fix,
// Drop and Move to group.

interface RowActionProps {
  ctx: FindingsContext;
  entry: TraceFinding;
  /** The block's writer; its failure line shows under the block. */
  send: Send;
  /** The element that names the row, which its repeated buttons are described by. */
  nameId: string;
}

/** The chat scope of this one entry. */
function useDiscuss({ ctx, entry }: RowActionProps): (prefill?: string) => void {
  const store = useStore();
  const ids = [entry.finding.id];
  const scope = { feature: ctx.feature, ids, group: null, label: scopeLabel(ids, null) };
  return (prefill) =>
    discussFindings(store, scope, prefill === undefined ? undefined : { prefill });
}

function MoveSubmenu(props: RowActionProps & { handOff: HandOff }) {
  const { ctx, entry, send, handOff } = props;
  const ids = [entry.finding.id];
  const move = (to: MoveTarget) => {
    const { hash } = ctx.ledger;
    if (hash !== null) void sendMove(ctx, send, { ids, hash, to });
  };
  return (
    <DropdownMenu.Sub>
      <DropdownMenu.SubTrigger disabled={ctx.gate.writeReason !== null}>
        Move to group
        <ChevronRight aria-hidden="true" className="findings-menu__end" />
      </DropdownMenu.SubTrigger>
      <DropdownMenu.Portal>
        <DropdownMenu.SubContent className="findings-menu" data-loom-plan="" sideOffset={4}>
          <MoveItems
            ids={ids}
            groups={ctx.trace.finding_groups}
            onPick={(group) => move({ group })}
            onNew={() => ctx.ask({ kind: "new-group", ids, send, from: handOff() })}
          />
        </DropdownMenu.SubContent>
      </DropdownMenu.Portal>
    </DropdownMenu.Sub>
  );
}

function MoreMenu(props: RowActionProps) {
  const { ctx, entry, send } = props;
  const discuss = useDiscuss(props);
  const { id } = entry.finding;
  return (
    <ActionMenu
      label={`More actions for ${id}`}
      face={<Ellipsis aria-hidden="true" />}
      blocked={ctx.gate.reason !== null}
      describedBy={ctx.gate.reasonId}
    >
      {(handOff) => (
        <>
          <DropdownMenu.Item
            onSelect={() => {
              handOff();
              discuss(PLAN_A_FIX_TEXT);
            }}
          >
            Plan a fix
          </DropdownMenu.Item>
          {tileOf(entry) !== "closed" && (
            <DropdownMenu.Item
              disabled={ctx.gate.writeReason !== null}
              onSelect={() => ctx.ask({ kind: "drop", ids: [id], send, from: handOff() })}
            >
              Drop…
            </DropdownMenu.Item>
          )}
          <MoveSubmenu {...props} handOff={handOff} />
        </>
      )}
    </ActionMenu>
  );
}

function Reopen({ ctx, entry, send, nameId }: RowActionProps) {
  const reopen = async () => {
    const { hash } = ctx.ledger;
    if (hash === null) return;
    const { id } = entry.finding;
    const settle = ctx.follow([id]);
    if (await send(() => setFindingStatus(ctx.feature, id, hash, { kind: "open" }))) {
      settle(`Reopened ${id}`);
    }
  };
  return (
    <DisabledReason
      look="quiet"
      size="sm"
      reason={ctx.gate.writeReason}
      reasonId={ctx.gate.reasonId}
      describedBy={nameId}
      onClick={() => void reopen()}
    >
      Reopen
    </DisabledReason>
  );
}

export function RowActions(props: RowActionProps) {
  const { ctx, entry, nameId } = props;
  const discuss = useDiscuss(props);
  return (
    <div className="maps-actions findings-row__actions">
      <DisabledReason
        look="quiet"
        size="sm"
        reason={ctx.gate.reason}
        reasonId={ctx.gate.reasonId}
        describedBy={nameId}
        onClick={() => discuss()}
      >
        Discuss in chat
      </DisabledReason>
      {tileOf(entry) === "closed" && <Reopen {...props} />}
      <MoreMenu {...props} />
    </div>
  );
}
