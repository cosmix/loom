import { useAtomValue } from "jotai";
import { ChevronDown, Plus } from "lucide-react";
import { useId, useMemo, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router";

import { Untrusted } from "@/plan/chat/visible-controls";
import { MoveIntoFeatureDialog } from "@/plan/home/move-into-feature";
import { SELECTION_HINT, SelectionBar, useSelection } from "@/plan/home/shelf-selection";
import { DEFAULT_SORT, shownPlans } from "@/plan/home/standalone-order";
import { FILTER_FROM, StandaloneTable } from "@/plan/home/standalone-table";
import {
  focusStateFilter,
  PlanSearch,
  StateInstrument,
  useStateFilter,
} from "@/plan/home/state-filter";
import { authorBlockReasonAtom, canAuthorAtom, movesAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { plural } from "@/plan/ui/plural";

import "./standalone-shelf.css";

/** Misplaced documents (visions, sections, metaplans): each keeps its own one-path move. */
function MoveRows({ onMove, reason }: { onMove: (path: string) => void; reason: string | null }) {
  const moves = useAtomValue(movesAtom);
  if (moves.length === 0) return null;
  return (
    <ul className="plan-list">
      {moves.map((offer) => {
        const path = offer.target;
        if (path === null) return null;
        return (
          <li key={offer.id} className="shelf__move">
            <span>
              Move <Untrusted text={path} /> into a feature
            </span>
            <DisabledReason reason={reason} onClick={() => onMove(path)} size="sm">
              Move plan
            </DisabledReason>
          </li>
        );
      })}
    </ul>
  );
}

/** The one action in the head, a sibling of the disclosure button at the row's end. */
function NewPlanAction({ reason }: { reason: string | null }) {
  const navigate = useNavigate();
  return (
    <div className="shelf__actions">
      <DisabledReason reason={reason} onClick={() => navigate("/new", { state: { small: true } })}>
        <Plus aria-hidden="true" />
        New standalone plan
      </DisabledReason>
    </div>
  );
}

/**
 * The head: a disclosure button inside the title (the words, the plan count and the chevron after
 * it) and the one action at the far end; under it what the shelf holds. The drawn count is out of
 * the button's name, and the words "4 plans" stand beside it for a screen reader. An empty shelf
 * keeps the title alone, and its own sentence stands under it.
 */
function ShelfHead({
  count,
  open,
  regionId,
  headingId,
  reason,
  onToggle,
}: {
  count: number;
  open: boolean;
  regionId: string;
  headingId: string;
  reason: string | null;
  onToggle: () => void;
}) {
  return (
    <div className="shelf__intro">
      <div className="shelf__head">
        <div className="shelf__titleline">
          <h2 id={headingId} className="shelf__heading">
            <button
              type="button"
              className="shelf__toggle"
              aria-expanded={open}
              aria-controls={regionId}
              onClick={onToggle}
            >
              <span className="shelf__title">Standalone plans</span>
              {count > 0 && (
                <span className="shelf__count" aria-hidden="true">
                  {count}
                </span>
              )}
              <ChevronDown aria-hidden="true" className="shelf__chevron" />
            </button>
          </h2>
          {count > 0 && <span className="sr-only">{plural(count, "plan")}</span>}
        </div>
        <NewPlanAction reason={reason} />
      </div>
      {count > 0 && <p className="shelf__lead">Bugfixes, performance work and small features.</p>}
    </div>
  );
}

/** The explanation an empty shelf opens with, unless misplaced documents already fill it. */
function ShelfEmpty() {
  const moves = useAtomValue(movesAtom);
  if (moves.length > 0) return null;
  return (
    <p className="plan-empty shelf__empty">
      Bugfixes and small changes that need no product spec live here.
    </p>
  );
}

/** Why authoring is blocked, or null: the server's reason is each control's own description. */
function useAuthorBlock(): string | null {
  const canAuthor = useAtomValue(canAuthorAtom);
  const blockReason = useAtomValue(authorBlockReasonAtom);
  return canAuthor ? null : (blockReason ?? "Authoring is unavailable");
}

/**
 * The shelf's state: the selection, the state filter, whether it is open (the reader's own choice
 * once made; until then it opens when told to or when it is empty), the search query and the plan
 * whose table row is hovered or focused. The query applies only while its field can be shown, so a
 * list that shrinks below FILTER_FROM never keeps rows hidden behind a field that is gone.
 */
function useShelfState(defaultOpen: boolean) {
  const selection = useSelection();
  const { plans, selected, select } = selection;
  const filter = useStateFilter(plans, selected, select);
  const [chosen, setChosen] = useState<boolean | null>(null);
  const open = chosen ?? (defaultOpen || plans.length === 0);
  const [query, setQuery] = useState("");
  const searchable = plans.length >= FILTER_FROM;
  const shownQuery = searchable ? query : "";
  const [hot, setHot] = useState<string | null>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const shown = useMemo(
    () => shownPlans(plans, shownQuery, DEFAULT_SORT, filter.states),
    [plans, shownQuery, filter.states],
  );
  // A row that left the table (a socket update filtered it away) can no longer clear its own hot
  // mark, so the mark is dropped, while rendering, once its plan is not among the shown rows.
  if (hot !== null && !shown.some((plan) => plan.path === hot)) setHot(null);
  return {
    ...selection,
    filter,
    open,
    setOpen: setChosen,
    query,
    setQuery,
    searchable,
    shownQuery,
    hot,
    setHot,
    ruler,
    // The pressed button leaves the page as the filter clears; focus goes to where the reader
    // keeps filtering instead of falling to the document.
    showAll: (search: boolean) => {
      filter.all();
      focusStateFilter(ruler.current, search);
    },
  };
}

type ShelfState = ReturnType<typeof useShelfState>;

/** The table or the empty shelf's explanation, folded away while the shelf is closed. */
function ShelfRegion(props: {
  id: string;
  shelf: ShelfState;
  reason: string | null;
  onMove: (paths: string[]) => void;
}): ReactNode {
  const { id, shelf, reason, onMove } = props;
  const { plans, selected } = shelf;
  return (
    <div id={id} hidden={!shelf.open}>
      {plans.length === 0 && <ShelfEmpty />}
      {plans.length > 0 && (
        <StandaloneTable
          plans={plans}
          selected={selected}
          query={shelf.shownQuery}
          states={shelf.filter.states}
          onShowAll={() => shelf.showAll(true)}
          onToggle={shelf.toggle}
          onSelect={shelf.select}
          hint={SELECTION_HINT}
          onHot={shelf.setHot}
          actions={
            selected.size > 0 && (
              <SelectionBar
                count={selected.size}
                reason={reason}
                onMove={() => onMove([...selected])}
                onClear={shelf.clear}
              />
            )
          }
        />
      )}
    </div>
  );
}

/**
 * Closed by default; an empty shelf opens so its explanation shows. `defaultOpen` lets a host
 * (the help scene) show the table without a click. The state instrument stays in view closed or
 * open, and pressing one of its columns opens the table filtered to that state.
 */
export function StandaloneShelf({ defaultOpen = false }: { defaultOpen?: boolean }) {
  const headingId = useId();
  const regionId = useId();
  const shelf = useShelfState(defaultOpen);
  const reason = useAuthorBlock();
  const [moving, setMoving] = useState<string[] | null>(null);
  const { plans, selected, open } = shelf;
  return (
    <section aria-labelledby={headingId} className="shelf">
      <MoveRows reason={reason} onMove={(path) => setMoving([path])} />
      <ShelfHead
        count={plans.length}
        open={open}
        regionId={regionId}
        headingId={headingId}
        reason={reason}
        onToggle={() => shelf.setOpen(!open)}
      />
      <StateInstrument
        ref={shelf.ruler}
        plans={plans}
        hot={shelf.hot}
        picked={shelf.filter.states}
        onToggle={(state) => {
          shelf.setOpen(true);
          shelf.filter.toggle(state);
        }}
        onAll={() => shelf.showAll(false)}
      >
        {open && shelf.searchable && <PlanSearch query={shelf.query} onQuery={shelf.setQuery} />}
      </StateInstrument>
      {/* Mounted before the first pick, so the first "1 selected" is announced: a live region
          that appears with its text is not. */}
      <span className="sr-only" aria-live="polite">
        {selected.size > 0 ? `${selected.size} selected` : ""}
      </span>
      <ShelfRegion id={regionId} shelf={shelf} reason={reason} onMove={setMoving} />
      <MoveIntoFeatureDialog
        paths={moving ?? []}
        open={moving !== null}
        onOpenChange={(next) => {
          if (!next) setMoving(null);
        }}
      />
    </section>
  );
}
