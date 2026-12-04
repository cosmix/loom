import { atom } from "jotai/vanilla";
import { digest } from "lib0/hash/sha256";
import * as Y from "yjs";

import { newId } from "@/plan/id";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { store as appStore, type Store } from "@/state/store";

import { openDatabase, transact } from "./offline-db";
import type { LiveDocHandle } from "./provider";

type Edit = { base: string; mine: string };
export type OfflineDraft = {
  draft_id: string;
  base_hash: string;
  base_text: string;
  text: string;
  saved_at: number;
};

type DraftPointers = { active?: string; kept: string[] };

function normalizedHash(text: string): string {
  // Match planning::sections::normalized_hash, including the final newline state.
  const normalized = text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(/[ \t]+$/g, ""))
    .join("\n");
  const bytes = digest(new TextEncoder().encode(normalized));
  return "sha256:" + Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

// sessionStorage survives reload but can be copied by a tab with an opener.
// Keep a browser lock for the page lifetime wherever Web Locks is available.
const claimedIds = new Set<string>();
async function claimId(id: string): Promise<boolean> {
  if (!navigator.locks || claimedIds.has(id)) return true;
  return new Promise<boolean>((resolve, reject) => {
    void navigator.locks
      .request("loom-live:" + id, { ifAvailable: true }, (lock) => {
        if (!lock) return resolve(false);
        claimedIds.add(id);
        resolve(true);
        return new Promise<void>(() => {});
      })
      .catch(reject);
  });
}

export class OfflineStore {
  readonly persistent;
  private readonly memory = new Map<string, OfflineDraft>();
  private readonly ids = new Map<string, DraftPointers>();
  private readonly saving = new Set<string>();
  private readonly scope: [string, string];
  private readonly tabStorage: Storage | null;
  private readonly restorePointers: boolean;
  private useDatabase: boolean;
  private database: Promise<IDBDatabase> | undefined;
  private tail: Promise<unknown> = Promise.resolve();

  constructor(
    project: string,
    person: string,
    tabStorage: Storage | null = null,
    restorePointers = true,
  ) {
    this.scope = [project, person];
    this.tabStorage = tabStorage;
    this.restorePointers = restorePointers;
    this.useDatabase = tabStorage !== null;
    this.persistent = atom(this.useDatabase);
  }

  get keepsAcrossReloads(): boolean {
    return this.useDatabase;
  }

  mayHaveDraft(path: string): boolean {
    const ids = this.ids.get(path);
    if (this.saving.has(path)) return true;
    if (ids) return !!ids.active || ids.kept.length > 0;
    try {
      return (
        this.restorePointers && this.useDatabase && !!this.tabStorage?.getItem(this.pointer(path))
      );
    } catch {
      this.useDatabase = false;
      return false;
    }
  }

  private inOrder<T>(operation: () => Promise<T>): Promise<T> {
    const result = this.tail.then(operation);
    this.tail = result.catch(() => {});
    return result;
  }

  private pointer(path: string): string {
    return "loom-live:" + JSON.stringify([...this.scope, path]);
  }

  private async pointers(path: string) {
    const cached = this.ids.get(path);
    if (cached) return cached;
    const ids: DraftPointers = { kept: [] };
    try {
      const raw = this.restorePointers && this.tabStorage?.getItem(this.pointer(path));
      if (raw) {
        // Older tabs stored just the active UUID. Subsequent ids are immutable returns.
        const [active, ...kept] = raw.split(",");
        if (active && (await claimId(active))) ids.active = active;
        for (const id of kept) if (await claimId(id)) ids.kept.push(id);
      }
    } catch {
      this.useDatabase = false;
    }
    this.ids.set(path, ids);
    return ids;
  }

  private remember(path: string, ids: DraftPointers) {
    try {
      if (ids.active || ids.kept.length) {
        this.tabStorage?.setItem(this.pointer(path), [ids.active ?? "", ...ids.kept].join(","));
      } else {
        this.tabStorage?.removeItem(this.pointer(path));
      }
    } catch {
      this.useDatabase = false;
    }
  }

  private async disk<T>(
    mode: IDBTransactionMode,
    operation: (edits: IDBObjectStore) => IDBRequest<T>,
  ): Promise<T | undefined> {
    if (!this.useDatabase) return;
    try {
      this.database ??= openDatabase();
      return await transact(await this.database, mode, operation);
    } catch {
      this.useDatabase = false;
    }
  }

  save(path: string, { base, mine }: Edit): Promise<void> {
    this.saving.add(path);
    return this.inOrder(async () => {
      const ids = await this.pointers(path);
      if (!ids.active) {
        ids.active = newId();
        if (!(await claimId(ids.active).catch(() => false))) this.useDatabase = false;
        this.remember(path, ids);
      }
      const id = ids.active;
      const draft = {
        draft_id: id,
        base_hash: normalizedHash(base),
        base_text: base,
        text: mine,
        saved_at: Date.now(),
      };
      this.memory.set(id, draft);
      this.saving.delete(path);
      await this.disk("readwrite", (edits) => edits.put(draft, [...this.scope, path, id]));
    });
  }

  private async read(path: string, id: string) {
    const cached = this.memory.get(id);
    if (cached) return cached;
    const key = [...this.scope, path, id];
    const draft = await this.disk<OfflineDraft | undefined>("readonly", (edits) => edits.get(key));
    if (draft) this.memory.set(id, draft);
    return draft;
  }

  take(path: string): Promise<OfflineDraft | undefined> {
    return this.inOrder(async () => {
      const { active, kept } = await this.pointers(path);
      const id = active ?? kept[0];
      if (id) return this.read(path, id);
    });
  }

  forReturn(path: string, includeActive: boolean) {
    return this.inOrder(async () => {
      const ids = await this.pointers(path);
      if (includeActive && ids.active) {
        ids.kept.push(ids.active);
        delete ids.active;
        this.remember(path, ids);
      }
      const drafts = await Promise.all(ids.kept.map((id) => this.read(path, id)));
      return drafts.filter((draft): draft is OfflineDraft => !!draft);
    });
  }

  clear(path: string, id: string): Promise<void> {
    return this.inOrder(async () => {
      const ids = await this.pointers(path);
      if (!ids.kept.includes(id)) return;
      await this.disk("readwrite", (edits) => edits.delete([...this.scope, path, id]));
      this.memory.delete(id);
      ids.kept = ids.kept.filter((kept) => kept !== id);
      this.remember(path, ids);
    });
  }
}

export function createMemoryStore(): OfflineStore {
  return new OfflineStore("", "");
}

const stores = new WeakMap<Store, Map<string, OfflineStore>>();

export function hostedDrafts(store: Store): OfflineStore | undefined {
  const server = store.get(serverInfoAtom);
  const person = store.get(youAtom)?.person?.id;
  if (!server?.hosted || !person) return;
  const scopes = stores.get(store) ?? new Map<string, OfflineStore>();
  const scope = JSON.stringify([server.project_key, person]);
  let drafts = scopes.get(scope);
  if (!drafts) {
    let storage: Storage | null = null;
    try {
      storage = window.sessionStorage;
    } catch {
      // The store can still keep drafts in memory for the life of this page.
    }
    // On browsers without Web Locks, fresh navigations must ignore copied
    // pointers. Reloads still recover the current tab's draft.
    const navigation = window.performance.getEntriesByType?.("navigation")[0] as
      | PerformanceNavigationTiming
      | undefined;
    const restorePointers = !!navigator.locks || navigation?.type !== "navigate";
    drafts = new OfflineStore(server.project_key, person, storage, restorePointers);
    scopes.set(scope, drafts);
    stores.set(store, scopes);
  }
  return drafts;
}

export async function save(path: string, edit: Edit): Promise<void> {
  await hostedDrafts(appStore)?.save(path, edit);
}

export async function take(path: string): Promise<OfflineDraft | undefined> {
  return hostedDrafts(appStore)?.take(path);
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
