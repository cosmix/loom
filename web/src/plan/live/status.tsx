import { useAtomValue } from "jotai/react";
import { atom } from "jotai/vanilla";
import { useEffect, useRef, useState, type JSX } from "react";
import type { Text } from "yjs";

import type { WritingMessage } from "@/plan/api/schema-live-writing";
import { Untrusted } from "@/plan/chat/visible-controls";
import { connectionPhaseAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { createPassages } from "./notices";
import type { OfflineRecovery } from "./offline-return";
import type { LiveDocHandle, LiveStatus } from "./provider";

export function createLiveWriting(store: Store, text: Text, offline?: OfflineRecovery) {
  const passages = createPassages(store, text);
  const disk = atom<{ status: Exclude<LiveStatus, "offline">; reason?: string | null }>({
    status: "saved",
  });
  const status = atom<LiveStatus>((get) =>
    get(connectionPhaseAtom) === "open" ? get(disk).status : "offline",
  );
  const reason = atom((get) => get(disk).reason);
  const pending: WritingMessage[] = [];
  let synced = false;

  function apply(message: WritingMessage) {
    if (message.event === "status") {
      store.set(disk, { status: message.status, reason: message.reason });
    } else if (message.event === "notice") {
      passages.addNotice(message.notice, message.range);
    } else {
      passages.flash(message.range, message.ms);
    }
  }

  return {
    ...passages,
    status,
    reason,
    isRemoved: () => store.get(passages.removed),
    localEdit() {
      if (store.get(disk).status === "saved") store.set(disk, { status: "saving" });
    },
    receive(message: WritingMessage) {
      const needsText = message.event === "flash" || (message.event === "notice" && message.range);
      if (needsText && !synced) pending.push(message);
      else apply(message);
    },
    synced() {
      synced = true;
      for (const { merged_at_ms, ...range } of offline?.takeOverlaps() ?? []) {
        passages.addNotice({ kind: "others_changed", merged_at_ms }, range);
      }
      for (const message of pending.splice(0)) apply(message);
    },
    close: passages.close,
  };
}

const labels: Record<LiveStatus, string> = {
  saved: "Saved",
  saving: "Saving…",
  offline: "Offline — edits kept in this browser",
  cant_write: "Can't write to disk",
};
const loading = atom<LiveStatus>("saving");
const noReason = atom(null);
const persistent = atom(true);

function useAnnouncement(status: LiveStatus, label: string) {
  const previous = useRef<LiveStatus | undefined>(undefined);
  const [announcement, setAnnouncement] = useState("");
  useEffect(() => {
    if (status === "saving" || status === previous.current) return;
    if (previous.current !== undefined) setAnnouncement(label);
    previous.current = status;
  }, [status, label]);
  return announcement;
}

export function LiveWriteStatus({
  handle,
}: {
  handle?: Pick<LiveDocHandle, "status" | "writing" | "offline">;
}): JSX.Element {
  const status = useAtomValue(handle?.status ?? loading);
  const reason = useAtomValue(handle?.writing?.reason ?? noReason);
  const keepsAcrossReloads = useAtomValue(handle?.offline?.persistent ?? persistent);
  const label =
    status === "offline" && !keepsAcrossReloads
      ? `${labels.offline} (not kept across reloads)`
      : labels[status];
  const announcement = useAnnouncement(status, label);
  return (
    <>
      <span
        role="group"
        aria-label={label}
        aria-description={status === "cant_write" ? (reason ?? undefined) : undefined}
        tabIndex={0}
        className="self-center text-[13px] text-muted-foreground"
      >
        {label}
        {status === "cant_write" && reason && (
          <span aria-hidden="true">
            {" "}
            — <Untrusted text={reason} />
          </span>
        )}
      </span>
      <span role="status" className="sr-only">
        {announcement}
      </span>
    </>
  );
}
