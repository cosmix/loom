import type { OfflineRecovery } from "./offline-return";

export type IncarnationChange = {
  path: string;
  previousIncarnation: string;
  incarnation: string;
  base: string;
  mine: string;
};

type IncarnationChangeHandler = (
  change: IncarnationChange,
  offline?: OfflineRecovery,
) => void | Promise<boolean>;

const recoverIncarnation: IncarnationChangeHandler = (_, offline) => offline?.recover();
let handler = recoverIncarnation;

export function onIncarnationChange(
  change: IncarnationChange,
  offline?: OfflineRecovery,
): void | Promise<boolean> {
  return offline ? handler(change, offline) : handler(change);
}

export function setIncarnationChangeHandler(fn = recoverIncarnation): void {
  handler = fn;
}
