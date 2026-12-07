import { Circle, CircleCheck, Square, TriangleAlert } from "lucide-react";
import type { ComponentType } from "react";

import type { RoomState } from "@/plan/api/schema-rooms";
import { ArrowSpinner } from "@/plan/ui/spinner";

type Glyph = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/**
 * A chat's state as the planner writes every status (ui/DESIGN.md, Status): one glyph and one
 * word. A state that is work in progress is led by the turning arrows; a chat that waits on a
 * decision takes the warning tone on its glyph, as the decision card does; the rest are still.
 */
const states: Record<RoomState, [string, Glyph]> = {
  starting: ["Starting", ArrowSpinner],
  idle: ["Idle", Circle],
  working: ["Working", ArrowSpinner],
  needs_answer: ["Needs an answer", TriangleAlert],
  wrapping_up: ["Wrapping up", ArrowSpinner],
  ended: ["Ended", CircleCheck],
  stopped: ["Stopped", Square],
};

export function RoomStateLabel({ state }: { state: RoomState }) {
  const [label, Glyph] = states[state];
  return (
    <span className="chat-room-state" data-state={state}>
      <Glyph className="chat-room-state-glyph" aria-hidden="true" />
      {label}
    </span>
  );
}
