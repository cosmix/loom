import { useId, type FocusEvent } from "react";
import { Link } from "react-router";

import type { StandalonePlanView } from "@/plan/api/schema";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { IsolatedSentence } from "@/plan/concept/sentence-text";
import { standalonePlanHref } from "@/plan/home/plan-href";
import { modifiedLabel, shortTitle, STATE_TONE } from "@/plan/home/standalone-order";
import { OTHER_GLYPHS, PLAN_STATE_WORD_GLYPHS } from "@/plan/ui/glyphs";

function Modified({ stamp, now }: { stamp: string | null; now: number }) {
  const label = modifiedLabel(stamp, now);
  if (label === null) return <span>unknown</span>;
  return (
    <time dateTime={stamp ?? undefined} title={label.title}>
      {label.text}
    </time>
  );
}

/** The flask after the title of a pressure-tested plan; the date is the latest record's. */
function PressureMark({ date }: { date: string }) {
  const Flask = OTHER_GLYPHS.pressureTested;
  return (
    <span className="shelf-table__pressure" title={visibleControls(`Pressure-tested ${date}`)}>
      <Flask aria-hidden="true" />
      <span className="sr-only">
        Pressure-tested <Untrusted text={date} />
      </span>
    </span>
  );
}

interface PlanRowProps {
  plan: StandalonePlanView;
  checked: boolean;
  selectLabel: string;
  now: number;
  onToggle: (path: string) => void;
  /** The plan path while the row is hovered or holds focus, else null (the thread strip's link). */
  onHot?: (path: string | null) => void;
}

/** The select box, named "Select <title>" from the title cell's own text. */
function PickCell(props: {
  checked: boolean;
  selectLabel: string;
  titleId: string;
  onToggle: () => void;
}) {
  const { checked, selectLabel, titleId, onToggle } = props;
  return (
    <td role="cell" className="shelf-table__select">
      {/* Named "Select <title>": the title can carry inline markup, so it is referenced, not
          copied into an attribute. */}
      <label className="shelf-table__pick">
        <input
          type="checkbox"
          checked={checked}
          aria-labelledby={`${selectLabel} ${titleId}`}
          onChange={onToggle}
        />
      </label>
    </td>
  );
}

function StateCell({ state }: { state: StandalonePlanView["state"] }) {
  const Glyph = PLAN_STATE_WORD_GLYPHS[state];
  return (
    <td role="cell" className="shelf-table__state">
      <span className="plan-status" data-state={state}>
        <Glyph aria-hidden="true" className={STATE_TONE[state]} />
        <Untrusted text={state} />
      </span>
    </td>
  );
}

/** The title as the link covering the row, the flask, then the file name on the same line. */
function TitleCell({ plan, titleId }: { plan: StandalonePlanView; titleId: string }) {
  return (
    <td role="cell" className="shelf-table__title">
      <div className="shelf-table__line">
        <div className="shelf-table__plan">
          {/* The link's box covers the row, so the whole row opens the plan: its summary when it
              has one, else its source. */}
          <Link to={standalonePlanHref(plan)} className="shelf-table__link">
            <span id={titleId}>
              <IsolatedSentence text={shortTitle(plan.title)} />
            </span>
          </Link>
          {plan.pressure_date !== null && <PressureMark date={plan.pressure_date} />}
        </div>
        <span className="shelf-table__slugtext" title={visibleControls(plan.slug)}>
          <Untrusted text={plan.slug} />
        </span>
      </div>
    </td>
  );
}

/**
 * One plan: the select box, the state (its glyph and word), the plan cell (the title as the link
 * covering the row, the flask, then the file name on the same wrapping line) and the Modified date.
 */
export function PlanRow({ plan, checked, selectLabel, now, onToggle, onHot }: PlanRowProps) {
  const titleId = useId();
  const hot = (path: string | null) => () => onHot?.(path);
  // Focus moving between the row's own controls (the box, then the link) keeps it hot.
  const leave = (event: FocusEvent<HTMLTableRowElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget)) onHot?.(null);
  };
  return (
    <tr
      role="row"
      data-selected={checked || undefined}
      data-state={plan.state}
      onPointerEnter={hot(plan.path)}
      onPointerLeave={hot(null)}
      onFocus={hot(plan.path)}
      onBlur={leave}
    >
      <PickCell
        checked={checked}
        selectLabel={selectLabel}
        titleId={titleId}
        onToggle={() => onToggle(plan.path)}
      />
      <StateCell state={plan.state} />
      <TitleCell plan={plan} titleId={titleId} />
      <td role="cell" className="shelf-table__modified">
        <Modified stamp={plan.last_change} now={now} />
      </td>
    </tr>
  );
}
