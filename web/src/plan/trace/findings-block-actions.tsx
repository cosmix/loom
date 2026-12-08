import { useStore } from "jotai/react";
import { Check, Ellipsis } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { useId } from "react";

import type { Importance } from "@/plan/api/schema-trace";
import { IMPORTANCES } from "@/plan/api/schema-trace";
import { visibleControls } from "@/plan/chat/visible-controls";
import { discussFindings, PLAN_A_FIX_TEXT, scopeLabel } from "@/plan/findings-chat/discuss";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { editGroup, overLimit, scopeGate } from "./findings-actions";
import { actionIds, blockIds, type Block } from "./findings-blocks";
import type { FindingsContext, Send } from "./findings-context";
import { focused } from "./findings-focus";
import { ActionMenu } from "./findings-menu";
import { IMPORTANCE_WORDS } from "./findings-model";

// A block's actions on its scope, and a group's own menu (rename, importance).

interface BlockProps {
  ctx: FindingsContext;
  block: Block;
  send: Send;
}

function GroupMenu({ ctx, block, send }: BlockProps & { block: Block & { kind: "group" } }) {
  const { group, importance } = block;
  const grade = (value: string) => {
    const { hash } = ctx.ledger;
    if (hash === null) return;
    const change = { importance: value as Importance };
    void send(() => editGroup(ctx.feature, group.id, hash, change));
  };
  return (
    <ActionMenu
      label={`Group options for ${visibleControls(group.title)}`}
      face={<Ellipsis aria-hidden="true" />}
      blocked={ctx.gate.writeReason !== null}
      describedBy={ctx.gate.reasonId}
    >
      {(handOff) => (
        <>
          <DropdownMenu.Item
            onSelect={() => ctx.ask({ kind: "rename", group, send, from: handOff() })}
          >
            Rename…
          </DropdownMenu.Item>
          <DropdownMenu.Separator className="findings-menu__rule" />
          <DropdownMenu.RadioGroup value={importance} onValueChange={grade}>
            {IMPORTANCES.map((value) => (
              <DropdownMenu.RadioItem key={value} value={value}>
                {IMPORTANCE_WORDS[value]}
                <DropdownMenu.ItemIndicator className="findings-menu__end">
                  <Check aria-hidden="true" />
                </DropdownMenu.ItemIndicator>
              </DropdownMenu.RadioItem>
            ))}
          </DropdownMenu.RadioGroup>
        </>
      )}
    </ActionMenu>
  );
}

/**
 * Discuss in chat, Plan a fix and Drop over the block's findings. A group's Plan a fix and Drop
 * leave out what is done; Discuss takes it too.
 */
function ScopeButtons({ ctx, block, ids, send }: BlockProps & { ids: string[] }) {
  const store = useStore();
  const overId = useId();
  const group = block.kind === "group" ? block.group.id : null;
  const fixable = actionIds(block);
  const scopeOf = (taken: string[]) => {
    return { feature: ctx.feature, ids: taken, group, label: scopeLabel(taken, group) };
  };
  const blockedBy = (count: number, reason: string | null) => {
    return { size: "sm", ...scopeGate(count, reason, ctx.gate.reasonId, overId) } as const;
  };
  const drop = () => ctx.ask({ kind: "drop", ids: fixable, send, from: focused() });
  const over = overLimit(ids.length);
  return (
    <>
      <DisabledReason
        {...blockedBy(ids.length, ctx.gate.reason)}
        onClick={() => discussFindings(store, scopeOf(ids))}
      >
        Discuss in chat
      </DisabledReason>
      {block.kind === "group" && fixable.length > 0 && (
        <DisabledReason
          {...blockedBy(fixable.length, ctx.gate.reason)}
          look="quiet"
          onClick={() => discussFindings(store, scopeOf(fixable), { prefill: PLAN_A_FIX_TEXT })}
        >
          Plan a fix
        </DisabledReason>
      )}
      {fixable.length > 0 && (
        <DisabledReason
          {...blockedBy(fixable.length, ctx.gate.writeReason)}
          look="quiet"
          onClick={drop}
        >
          Drop
        </DisabledReason>
      )}
      {over !== null && (
        <span id={overId} className="plan-fine">
          {over}
        </span>
      )}
    </>
  );
}

export function BlockActions(props: BlockProps) {
  const { ctx, block } = props;
  const ids = blockIds(block);
  if (!ctx.gate.triage || (ids.length === 0 && block.kind !== "group")) return null;
  return (
    <div className="maps-actions findings-block__actions">
      {ids.length > 0 && <ScopeButtons {...props} ids={ids} />}
      {block.kind === "group" && <GroupMenu {...props} block={block} />}
    </div>
  );
}
