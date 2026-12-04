import * as Y from "yjs";
import type { Store } from "@/state/store";
import type { OfflineStore } from "./offline-store";
import type { LiveDocHandle } from "./provider";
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

type Checkpoint = { clock: number; revision: number; text: string };
type Replica = Pick<LiveDocHandle, "path" | "ytext" | "ydoc" | "onAck">;

export function trackOfflineEdits(handle: Replica, store: Store, drafts?: OfflineStore) {
  return new OfflineEdits(handle, store, drafts);
}

class OfflineEdits {
  base = "";
  private revision = 0;
  private confirmed = 0;
  private confirmedClock = 0;
  private localClock?: number;
  private wrote = false;
  private timer?: ReturnType<typeof setTimeout>;
  private readonly checkpoints: Checkpoint[] = [];
  private readonly handle: Replica;
  private readonly store: Store;
  private readonly drafts?: OfflineStore;
  private readonly stop: () => void;

  constructor(handle: Replica, store: Store, drafts?: OfflineStore) {
    this.handle = handle;
    this.store = store;
    this.drafts = drafts;
    this.stop = handle.onAck((vector) => this.acknowledge(vector));
    if (drafts) {
      document.addEventListener("visibilitychange", this.visibilityChanged);
      window.addEventListener("pagehide", this.flush);
    }
  }

  dirty() {
    return this.revision !== this.confirmed;
  }

  localEdit(clock: number | undefined) {
    this.revision++;
    // A vector alone cannot confirm a delete-only transaction.
    this.localClock = clock;
    this.schedule();
  }

  sent() {
    const clock = this.localClock;
    if (clock === undefined || clock <= (this.checkpoints.at(-1)?.clock ?? this.confirmedClock))
      return;
    this.checkpoints.push({ clock, revision: this.revision, text: this.handle.ytext.toString() });
  }

  remoteEdit() {
    if (!this.dirty()) this.base = this.handle.ytext.toString();
  }

  private acknowledge(vector: Uint8Array) {
    let clock: number;
    try {
      clock = Y.decodeStateVector(vector).get(this.handle.ydoc.clientID) ?? 0;
    } catch {
      return;
    }
    let checkpoint: Checkpoint | undefined;
    while (this.checkpoints.length && this.checkpoints[0].clock <= clock) {
      checkpoint = this.checkpoints.shift();
    }
    if (!checkpoint) return;
    this.base = checkpoint.text;
    this.confirmedClock = checkpoint.clock;
    this.confirmed = checkpoint.revision;
    if (this.dirty()) {
      this.schedule();
    } else {
      this.cancel();
      if (this.wrote) this.persist(this.base);
    }
  }

  private persist(mine: string) {
    const drafts = this.drafts;
    if (!drafts) return;
    void drafts.save(this.handle.path, { base: this.base, mine }).then(() => {
      this.store.set(drafts.persistent, drafts.keepsAcrossReloads);
    });
  }

  private cancel() {
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  private schedule() {
    if (!this.drafts) return;
    this.cancel();
    this.timer = setTimeout(this.flush, 300);
  }

  private flush = () => {
    if (this.timer === undefined) return;
    this.cancel();
    if (!this.dirty() && !this.wrote) return;
    this.wrote = true;
    this.persist(this.dirty() ? this.handle.ytext.toString() : this.base);
  };

  private visibilityChanged = () => {
    if (document.visibilityState === "hidden") this.flush();
  };

  close() {
    this.flush();
    this.stop();
    if (this.drafts) {
      document.removeEventListener("visibilitychange", this.visibilityChanged);
      window.removeEventListener("pagehide", this.flush);
    }
  }
}
