import { backoffDelay, parseJson, resolveTransport } from "@/api/socket-core";
import { apiGet } from "@/plan/api/client";
import {
  socketMessageSchema,
  serverInfoSchema,
  type ClientMessage,
  type PlanMessage,
} from "@/plan/api/schema";
import { sessionAtom } from "@/plan/chat/model";
import { applyCommentsMessageAtom } from "@/plan/comments/state";
import { applyInboxMessageAtom } from "@/plan/inbox/state";
import { handlePresenceList } from "@/plan/live/presence-atoms";
import { applyReviewsMessageAtom } from "@/plan/reviews/state";
import {
  authoringAtom,
  backgroundAtom,
  connectionAtom,
  connectionEpochAtom,
  draftTeamAtom,
  kickoffAtom,
  kickoffDraftsAtom,
  presenceAtom,
  projectAtom,
  serverInfoAtom,
  signedOutAtom,
  stoppingAtom,
  unauthorizedAtom,
  youAtom,
  type ConnectionPhase,
} from "@/plan/state/atoms";
import { commandsFrameAtom, commandsResyncAtom } from "@/plan/state/commands-atom";
import type { Store } from "@/state/store";

type PlanMessageType = PlanMessage["type"];
type Phase = ConnectionPhase;
type HelloMessage = Extract<PlanMessage, { type: "hello" }>;
type SocketDeps = {
  WebSocketImpl?: typeof WebSocket;
  setTimeout?: typeof setTimeout;
  clearTimeout?: typeof clearTimeout;
};
const DELAYS = [1000, 2000, 5000, 10000] as const;
const OPEN = 1;

class PlanSocketConnection {
  private readonly store: Store;
  private readonly Socket: typeof WebSocket;
  private readonly schedule: typeof setTimeout;
  private readonly cancel: typeof clearTimeout;
  private readonly url: string;
  private readonly handlers = new Set<(message: PlanMessage) => void>();
  private readonly binaryHandlers = new Set<(frame: ArrayBuffer) => void>();
  private readonly resyncHandlers = new Set<() => void>();
  private socket: WebSocket | undefined;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private stopped = false;
  private stopAuth: (() => void) | undefined;
  private attempts = 0;
  private receivedHello = false;

  constructor(store: Store, deps: SocketDeps) {
    this.store = store;
    const transport = resolveTransport({
      WebSocket: deps.WebSocketImpl,
      setTimeout: deps.setTimeout,
      clearTimeout: deps.clearTimeout,
    });
    this.Socket = transport.Socket;
    this.schedule = transport.schedule;
    this.cancel = transport.cancel;
    this.url = transport.url("/ws");
  }

  start(): void {
    const onAuthChange = () => {
      if (this.store.get(signedOutAtom)) this.stopForAuth("signed_out");
      else if (this.store.get(unauthorizedAtom)) this.stopForAuth("unauthorized");
    };
    const stopUnauthorized = this.store.sub(unauthorizedAtom, onAuthChange);
    const stopSignedOut = this.store.sub(signedOutAtom, onAuthChange);
    this.stopAuth = () => {
      stopUnauthorized();
      stopSignedOut();
    };
    if (this.store.get(signedOutAtom)) {
      this.stopForAuth("signed_out");
      return;
    }
    this.setPhase("connecting");
    void this.probe();
  }

  send(message: ClientMessage): boolean {
    const socket = this.writableSocket();
    if (!socket) return false;
    socket.send(JSON.stringify(message));
    return true;
  }

  sendBinary(bytes: Uint8Array): boolean {
    const socket = this.writableSocket();
    if (!socket) return false;
    const { buffer, byteOffset, byteLength } = bytes;
    socket.send(
      buffer instanceof ArrayBuffer
        ? new Uint8Array(buffer, byteOffset, byteLength)
        : bytes.slice(),
    );
    return true;
  }

  private writableSocket(): WebSocket | undefined {
    const socket = this.socket;
    if (this.store.get(connectionAtom).phase === "open" && socket?.readyState === OPEN) {
      return socket;
    }
  }

  subscribe<K extends PlanMessageType>(
    type: K,
    handler: (message: Extract<PlanMessage, { type: K }>) => void,
  ): () => void {
    const dispatch = (message: PlanMessage) => {
      if (message.type === type) handler(message as Extract<PlanMessage, { type: K }>);
    };
    this.handlers.add(dispatch);
    return () => {
      this.handlers.delete(dispatch);
    };
  }

  onBinary(handler: (frame: ArrayBuffer) => void): () => void {
    this.binaryHandlers.add(handler);
    return () => {
      this.binaryHandlers.delete(handler);
    };
  }

  onResync(handler: () => void): () => void {
    this.resyncHandlers.add(handler);
    return () => {
      this.resyncHandlers.delete(handler);
    };
  }

  dispose(): void {
    this.stopAuth?.();
    this.stopped = true;
    if (this.timer !== undefined) this.cancel(this.timer);
    this.socket?.close();
    this.socket = undefined;
    this.handlers.clear();
    this.binaryHandlers.clear();
    this.resyncHandlers.clear();
  }

  private stopForAuth(phase: "unauthorized" | "signed_out"): void {
    this.stopped = true;
    if (this.timer !== undefined) {
      this.cancel(this.timer);
      this.timer = undefined;
    }
    const current = this.socket;
    this.socket = undefined;
    current?.close();
    this.setPhase(phase);
  }

  // Clearing `socket` first makes the retired socket's handlers ignore its close event.
  private resync(): void {
    const current = this.socket;
    this.socket = undefined;
    current?.close();
    this.retry();
  }

  private setPhase(next: Phase): void {
    this.store.set(connectionAtom, (current) => ({
      ...current,
      phase: next,
      everOpen: current.everOpen || next === "open",
    }));
  }

  private retry(): void {
    if (this.stopped || this.timer !== undefined) return;
    this.setPhase("reconnecting");
    const delay = backoffDelay(DELAYS, this.attempts);
    this.attempts += 1;
    this.timer = this.schedule(() => {
      this.timer = undefined;
      void this.probe();
    }, delay);
  }

  private applyHello(message: HelloMessage): void {
    this.store.set(youAtom, message.you);
    this.store.set(serverInfoAtom, message.server);
    this.store.set(projectAtom, {
      checklists: message.checklists,
      standalone: message.standalone,
      moves: message.moves,
    });
    this.store.set(presenceAtom, message.presence);
    this.store.set(authoringAtom, message.authoring);
    this.store.set(stoppingAtom, message.server.stopping);
    this.store.set(kickoffAtom, null);
    this.store.set(draftTeamAtom, null);
    this.store.set(backgroundAtom, null);
    this.store.set(commandsResyncAtom);
    this.attempts = 0;
    // Atoms first, then the epoch, then the resync callbacks: a callback that
    // refetches must see the new snapshot and the bumped epoch.
    if (this.receivedHello) {
      this.store.set(connectionEpochAtom, (epoch) => epoch + 1);
      this.resyncHandlers.forEach((handler) => handler());
    }
    this.receivedHello = true;
  }

  private apply(message: PlanMessage): void {
    switch (message.type) {
      case "hello":
        this.applyHello(message);
        break;
      case "presence":
        this.store.set(presenceAtom, { entries: message.entries });
        break;
      case "live_presence":
        handlePresenceList(this.store, message);
        break;
      case "comments":
        this.store.set(applyCommentsMessageAtom, message);
        break;
      case "inbox":
        this.store.set(applyInboxMessageAtom, message);
        break;
      case "reviews":
        this.store.set(applyReviewsMessageAtom, message);
        break;
      case "authoring":
        this.store.set(authoringAtom, { holder: message.holder });
        break;
      case "checklist": {
        const { type: _type, ...project } = message;
        this.store.set(projectAtom, project);
        break;
      }
      case "kickoff": {
        const { type: _type, ...kickoff } = message;
        this.store.set(kickoffAtom, kickoff);
        break;
      }
      case "kickoff_drafts":
        this.store.set(kickoffDraftsAtom, message.drafts);
        break;
      case "draft_team": {
        const { type: _type, ...draftTeam } = message;
        this.store.set(draftTeamAtom, draftTeam);
        break;
      }
      case "background": {
        // `backgroundAtom` holds one frame: another session's would empty the chat's task list.
        const session = this.store.get(sessionAtom);
        if (session !== null && session.id !== message.session) break;
        const { type: _type, ...frame } = message;
        this.store.set(backgroundAtom, frame);
        break;
      }
      case "commands": {
        const { type: _type, ...frame } = message;
        this.store.set(commandsFrameAtom, frame);
        break;
      }
      case "server_stopping":
        this.store.set(stoppingAtom, true);
        break;
      case "signed_out":
        this.store.set(signedOutAtom, true);
        break;
      case "refused":
        break;
    }
  }

  private receive(data: unknown): void {
    if (data instanceof ArrayBuffer) {
      this.binaryHandlers.forEach((handler) => handler(data));
      return;
    }
    const json = parseJson(data);
    if (json.ok === false) {
      console.warn("plan socket: invalid frame", json.error);
      this.resync();
      return;
    }
    const parsed = socketMessageSchema.safeParse(json.value);
    if (!parsed.success) {
      console.warn("plan socket: invalid frame", parsed.error);
      this.resync();
      return;
    }
    this.store.set(connectionAtom, (current) => ({ ...current, lastMessageAt: Date.now() }));
    this.apply(parsed.data);
    this.handlers.forEach((handler) => handler(parsed.data));
  }

  private openSocket(): void {
    let current: WebSocket;
    try {
      current = new this.Socket(this.url);
    } catch {
      this.retry();
      return;
    }
    current.binaryType = "arraybuffer";
    this.socket = current;
    current.onopen = () => {
      if (!this.stopped && this.socket === current) this.setPhase("open");
    };
    current.onmessage = (event) => {
      if (!this.stopped && this.socket === current) this.receive(event.data);
    };
    current.onclose = () => {
      if (this.stopped || this.socket !== current) return;
      this.socket = undefined;
      this.retry();
    };
    current.onerror = () => {
      if (this.stopped || this.socket !== current) return;
      this.resync();
    };
  }

  private async probe(): Promise<void> {
    if (this.stopped) return;
    const result = await apiGet("/api/server", serverInfoSchema);
    if (this.stopped) return;
    if (!result.ok) {
      if (result.status === 401) {
        const signedOut = result.error === "not_signed_in";
        const authAtom = signedOut ? signedOutAtom : unauthorizedAtom;
        this.store.set(authAtom, true);
        // The atom may already be set when a connection starts.
        if (!this.stopped) this.stopForAuth(signedOut ? "signed_out" : "unauthorized");
      } else this.retry();
      return;
    }
    this.openSocket();
  }
}

const socketsByStore = new WeakMap<Store, ReturnType<typeof connectPlanSocket>>();

export function getPlanSocket(store: Store) {
  return socketsByStore.get(store);
}

export function connectPlanSocket(store: Store, deps: SocketDeps = {}) {
  const connection = new PlanSocketConnection(store, deps);
  // Arrow members, not the class instance: callers may destructure the handle.
  const handle = {
    send: (message: ClientMessage): boolean => connection.send(message),
    sendBinary: (bytes: Uint8Array): boolean => connection.sendBinary(bytes),
    subscribe: <K extends PlanMessageType>(
      type: K,
      handler: (message: Extract<PlanMessage, { type: K }>) => void,
    ): (() => void) => connection.subscribe(type, handler),
    onBinary: (handler: (frame: ArrayBuffer) => void): (() => void) => connection.onBinary(handler),
    onResync: (handler: () => void): (() => void) => connection.onResync(handler),
    dispose: (): void => {
      if (socketsByStore.get(store) === handle) socketsByStore.delete(store);
      connection.dispose();
    },
  };
  socketsByStore.set(store, handle);
  connection.start();
  return handle;
}
