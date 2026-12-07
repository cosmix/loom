import { dateOf, dayFromKey, dayOf } from "@/lib/statistics/days";
import { dayLabel, plural, spanText, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

/// Past this many columns the calendar takes the whole row, so its cells stay legible.
const WIDE_WEEKS = 26;

/// The day and month of the calendar day "2026-11-05", as the page writes dates.
export function keyLabel(date: string): string {
  return dayLabel(dateOf(dayFromKey(date)));
}

/// "5 Nov – 4 Dec · 30 days", with the years when the window crosses one.
export function windowText({ from, to, days }: StatsView["window"]): string {
  return `${spanText({ from: dayOf(from), to: dayOf(to) })} · ${plural(days, "day")}`;
}

/// 0 for no value, otherwise one of four steps of the calendar's single hue.
function level(value: number, max: number): number {
  if (value <= 0 || max <= 0) return 0;
  return Math.ceil(Math.min(1, value / max) * 4);
}

interface CalendarDaysProps {
  calendar: StatsView["calendar"];
  window: StatsView["window"];
  /// 7 flags, Monday first.
  weekdays: readonly boolean[];
  format: (value: number) => string;
}

/// One cell per day, a column per week. A display only: the day table is its text equivalent.
export function CalendarDays({ calendar, window, weekdays, format }: CalendarDaysProps) {
  const { days, max } = calendar;
  const wide = days.length > WIDE_WEEKS * 7;
  return (
    <div className={wide ? "st-sel-view st-sel-wide" : "st-sel-view"}>
      <span className="eyebrow">By day · the outlined days are the selected dates</span>
      <div className="st-cal-frame">
        <div className="st-cal-names" aria-hidden="true">
          {WEEKDAY_NAMES.map((name, index) => (
            <span key={name}>{index % 2 === 0 ? name : ""}</span>
          ))}
        </div>
        <div
          className="st-cal"
          role="img"
          aria-label={`Activity per day; selected dates ${windowText(window)}`}
        >
          {days.map((day, index) => {
            const left = !weekdays[day.weekday];
            const state = left ? "st-cd st-cd-left" : day.inWindow ? "st-cd st-cd-in" : "st-cd";
            return (
              <span
                key={day.date}
                className={state}
                data-level={level(day.value, max)}
                style={index === 0 ? { gridRowStart: day.weekday + 1 } : undefined}
                title={`${WEEKDAY_NAMES[day.weekday]} ${keyLabel(day.date)} · ${format(day.value)}`}
              />
            );
          })}
        </div>
      </div>
      <div className="st-ends st-cal-axis">
        <span>{days.length > 0 ? keyLabel(days[0].date) : ""}</span>
        <span>today</span>
      </div>
    </div>
  );
}
