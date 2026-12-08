import { CalendarDays } from "@/components/statistics/calendar-days";
import type { SelectionProps } from "@/components/statistics/date-strip";
import { measureText } from "@/components/statistics/format";
import { HourBars, WeekdayBars } from "@/components/statistics/profile-bars";

import "./statistics-selection.css";

function Heading({ selection }: { selection: string }) {
  return (
    <div className="st-split">
      <div>
        <h3 className="st-title">Pick the time you want to look at</h3>
        <p className="st-sub">
          Drag a grip or the tinted band on the weekday and hour charts, or click a bar to leave it
          out. A band dragged past the edge wraps round.
        </p>
      </div>
      <p className="st-sel-now">{selection}</p>
    </div>
  );
}

/// The three linked views of the time selection: days, weekdays and hours.
export function TimeSelection(props: SelectionProps) {
  const { view } = props;
  return (
    <section className="st-card">
      <Heading selection={view.selection.label} />
      <div className="st-sel-views">
        <CalendarDays
          calendar={view.calendar}
          window={view.window}
          weekdays={view.selection.weekdays}
          format={measureText(view)}
        />
        <WeekdayBars {...props} height={150} readout />
        <HourBars {...props} height={150} tickEvery={3} readout />
      </div>
    </section>
  );
}
