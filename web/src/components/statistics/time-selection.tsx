import { CalendarDays } from "@/components/statistics/calendar-days";
import { measureText } from "@/components/statistics/format";
import { ProfileBars } from "@/components/statistics/profile-bars";
import { hourName, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import type { StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-selection.css";

const LONG_WEEKDAYS = [
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
  "Sunday",
];
const HOUR_NAMES = Array.from({ length: 24 }, (_, hour) => hourName(hour));
const HOUR_TICKS = HOUR_NAMES.map((name, hour) => (hour % 3 === 0 ? name.slice(0, 2) : ""));

interface TimeSelectionProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

function Heading({ selection }: { selection: string }) {
  return (
    <div className="st-split">
      <div>
        <h3 className="st-title">Pick the time you want to look at</h3>
        <p className="st-sub">
          Drag the handles under the weekday and hour charts here, and under any metric row below
          for the dates; grab a range by its middle to move it without changing its length. Every
          figure on the page follows.
        </p>
      </div>
      <p className="st-sel-now">{selection}</p>
    </div>
  );
}

/// The three linked views of the time selection: days, weekdays and hours.
export function TimeSelection({ view, params, onParams }: TimeSelectionProps) {
  const measure = view.unitLabel.toLowerCase();
  const format = measureText(view);
  return (
    <section className="st-card">
      <Heading selection={view.selection.label} />
      <div className="st-sel-views">
        <CalendarDays
          calendar={view.calendar}
          window={view.window}
          weekdays={view.selection.weekdays}
          format={format}
        />
        <ProfileBars
          heading="By weekday · drag the handles, or click a bar"
          name={`Weekdays by ${measure}`}
          bars={view.byWeekday}
          steps={LONG_WEEKDAYS}
          ticks={WEEKDAY_NAMES}
          label="weekday"
          format={format}
          figures
          list={params.weekdays}
          onList={(weekdays) => onParams({ ...params, weekdays })}
        />
        <ProfileBars
          heading="By hour of day · drag the handles, or click a bar"
          name={`Hours of the day by ${measure}`}
          bars={view.byHour}
          steps={HOUR_NAMES}
          ticks={HOUR_TICKS}
          label="hour"
          format={format}
          figures={false}
          list={params.hours}
          onList={(hours) => onParams({ ...params, hours })}
        />
      </div>
    </section>
  );
}
