import { useAtomValue, useStore } from "jotai";
import { useEffect, useId, useRef, useState, type RefObject } from "react";
import { Link, useNavigate } from "react-router";

import {
  getKickoffDraft,
  type KickoffDraftDetail,
  type KickoffDraftView,
} from "@/plan/api/schema-kickoff";
import { continueKickoff, discardKickoff, setAsideKickoff } from "@/plan/chat/commands";
import { sessionAtom } from "@/plan/chat/model";
import { Untrusted } from "@/plan/chat/visible-controls";
import { draftTitle, kickoffHref, waitForKickoffSession } from "@/plan/new/kickoff-state";
import { KIND_WORD } from "@/plan/new/kickoff-head";
import { DecisionsRow, ProblemRow, QuestionsRow } from "@/plan/new/taking-shape";
import { authorBlockReasonAtom, canAuthorAtom, kickoffDraftsAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { LoadState } from "@/plan/ui/load-state";

type Load =
  | { status: "loading" }
  | { status: "missing" }
  | { status: "error"; message: string }
  | { status: "ready"; detail: KickoffDraftDetail };

/**
 * One draft command at a time, gated like the proposal's actions: `canAuthorAtom` through
 * `DisabledReason`. `run` resolves true when the server accepted the command.
 */
function useDraftCommand() {
  const store = useStore();
  const canAuthor = useAtomValue(canAuthorAtom);
  const blockReason = useAtomValue(authorBlockReasonAtom);
  const [pending, setPending] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const reason = !canAuthor
    ? (blockReason ?? "Authoring is unavailable")
    : pending
      ? "Waiting for the server"
      : null;
  const run = async (action: () => Promise<unknown>): Promise<boolean> => {
    if (!store.get(canAuthorAtom) || pending) return false;
    setPending(true);
    setStatus(null);
    try {
      await action();
      return true;
    } catch (cause) {
      setStatus(cause instanceof Error ? cause.message : String(cause));
      return false;
    } finally {
      setPending(false);
    }
  };
  return { reason, status, run };
}

function CommandStatus({ status }: { status: string | null }) {
  if (status === null) return null;
  return (
    <p role="status" className="plan-fine">
      <Untrusted text={status} />
    </p>
  );
}

/**
 * Above the empty New work form while a kickoff is running: the way back into it, or a way to put
 * it down. Setting it aside ends the session and keeps the draft, so the form is usable again.
 * While the session is closing, the notice says so and offers Stop now, which skips the closing
 * write.
 */
export function OpenDraftNotice({ draft }: { draft: KickoffDraftView }) {
  const store = useStore();
  const { reason, status, run } = useDraftCommand();
  const session = useAtomValue(sessionAtom);
  const ending = session?.id === draft.session && session.state === "ending";
  return (
    <div className="kickoff-open">
      {/* Polite regions, so the change to "being set aside" and the Stop now it brings are heard.
          The chat's own regions name the session state ("Writing final notes"), never these words. */}
      <p aria-live="polite" aria-atomic="true" className="kickoff-open__text">
        <Untrusted text={draftTitle(draft)} /> {ending ? "is being set aside…" : "is still open"}
      </p>
      <span aria-live="polite" className="sr-only">
        {ending ? "Stop now skips its closing write." : ""}
      </span>
      <div className="kickoff-open__actions">
        <Link to={kickoffHref(draft.session)} data-look="secondary" className="plan-button">
          Continue
        </Link>
        <DisabledReason
          reason={ending ? "Setting aside" : reason}
          look="quiet"
          onClick={() => void run(() => setAsideKickoff(store, draft.session))}
        >
          Set it aside
        </DisabledReason>
        {ending && (
          <DisabledReason
            reason={reason}
            look="quiet"
            onClick={() => void run(() => setAsideKickoff(store, draft.session, true))}
          >
            Stop now
          </DisabledReason>
        )}
      </div>
      <CommandStatus status={status} />
    </div>
  );
}

function useDraftDetail(id: string): Load {
  // The list says when the server stopped running this kickoff; the detail fetched while it ran
  // still reads live, so the change is the cue to fetch again.
  const live = useAtomValue(kickoffDraftsAtom).find((entry) => entry.session === id)?.live;
  const [loaded, setLoaded] = useState<{ id: string; state: Load } | null>(null);
  // Only turning not running refetches. Continuing a draft deletes it (live becomes undefined); a
  // fetch then would 404 under the actions that are waiting for the new session.
  const [stops, setStops] = useState(0);
  const before = useRef(live);
  useEffect(() => {
    if (before.current !== false && live === false) setStops((count) => count + 1);
    before.current = live;
  }, [live]);
  useEffect(() => {
    let active = true;
    void getKickoffDraft(id).then((result) => {
      if (!active) return;
      const state: Load = result.ok
        ? { status: "ready", detail: result.value }
        : result.status === 404
          ? { status: "missing" }
          : { status: "error", message: result.message };
      setLoaded({ id, state });
    });
    return () => {
      active = false;
    };
  }, [id, stops]);
  return loaded?.id === id ? loaded.state : { status: "loading" };
}

/**
 * Whether an entry of `written` is a folder. The server lists the draft's document, always a
 * `.md` file, and for a plan its brief bundle, a directory named by the plan's slug (which never
 * holds a dot); deleting the bundle removes everything in it.
 */
function isFolder(path: string): boolean {
  return !path.endsWith(".md");
}

/** The files a draft wrote, with a note when git history still holds some. */
function WrittenFiles({ written, committed }: { written: string[]; committed: boolean }) {
  return (
    <>
      <ul className="m-0 basis-full list-none p-0 font-mono text-xs break-all">
        {written.map((path) => (
          <li key={path}>
            <Untrusted text={path} />
            {isFolder(path) && (
              <>
                <span data-folder="">/</span>
                <span className="font-sans"> and everything in it</span>
              </>
            )}
          </li>
        ))}
      </ul>
      {committed && (
        <p className="plan-fine">Some of these files are committed; git history still has them.</p>
      )}
    </>
  );
}

/**
 * The in-page confirm (never a browser dialog). A draft that wrote nothing is discarded as the
 * draft file alone; one that wrote files lists them and asks before deleting them too. When git
 * history holds some of them the server never deletes them (Delete for good refuses), so the
 * confirm offers the draft alone and says the files stay.
 */
function DiscardConfirm({
  written,
  committed,
  reason,
  onDiscard,
  onKeep,
}: {
  written: string[];
  committed: boolean;
  reason: string | null;
  onDiscard: (deleteFiles: boolean) => void;
  onKeep: () => void;
}) {
  const deleting = written.length > 0 && !committed;
  const group = useRef<HTMLDivElement>(null);
  // Focus lands in the confirm when it opens; Escape closes it like Keep it (DESIGN.md, Focus).
  useEffect(() => group.current?.focus(), []);
  const question = deleting
    ? "Delete this draft and the files it wrote?"
    : committed
      ? "Discard this draft? The files it wrote are committed and stay."
      : "Discard this draft? It cannot be brought back.";
  return (
    <div
      ref={group}
      tabIndex={-1}
      role="group"
      aria-label={deleting ? "Confirm delete" : "Confirm discard"}
      className="kickoff-draft__confirm"
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        onKeep();
      }}
    >
      <p>{question}</p>
      {written.length > 0 && <WrittenFiles written={written} committed={committed} />}
      <DisabledReason reason={reason} onClick={() => onDiscard(deleting)}>
        {deleting ? "Delete for good" : committed ? "Discard the draft" : "Discard for good"}
      </DisabledReason>
      <DisabledReason reason={null} look="quiet" onClick={onKeep}>
        Keep it
      </DisabledReason>
    </div>
  );
}

/**
 * When the confirm closes (Keep it, Escape), focus goes back to the Delete or Discard button that
 * opened it, the only quiet button in `container` then. The selector reads the look because
 * `DisabledReason` forwards neither a ref nor `data-*` attributes.
 */
function useRestoreFocus(container: RefObject<HTMLDivElement | null>, confirming: boolean) {
  const wasConfirming = useRef(false);
  useEffect(() => {
    if (wasConfirming.current && !confirming) {
      container.current?.querySelector<HTMLButtonElement>('button[data-look="quiet"]')?.focus();
    }
    wasConfirming.current = confirming;
  }, [container, confirming]);
}

function DraftActions({ detail }: { detail: KickoffDraftDetail }) {
  const session = detail.draft.session;
  const { written, committed } = detail;
  const store = useStore();
  const navigate = useNavigate();
  const { reason, status, run } = useDraftCommand();
  const [confirming, setConfirming] = useState(false);
  const actions = useRef<HTMLDivElement>(null);
  useRestoreFocus(actions, confirming);
  const [late, setLate] = useState(false);
  const wait = useRef<AbortController | null>(null);
  useEffect(() => () => wait.current?.abort(), []);
  const resume = async () => {
    const previous = store.get(sessionAtom)?.id ?? null;
    if (!(await run(() => continueKickoff(store, session)))) return;
    // The route moves this tab to the new conversation once its session is recorded.
    wait.current = new AbortController();
    setLate(false);
    void waitForKickoffSession(store, previous, wait.current.signal, () => setLate(true));
  };
  const discard = async (deleteFiles: boolean) => {
    if (await run(() => discardKickoff(store, session, deleteFiles))) {
      void navigate("/new", { replace: true });
    }
  };
  return (
    <div ref={actions} className="kickoff-draft__actions">
      {confirming ? (
        <DiscardConfirm
          written={written}
          committed={committed}
          reason={reason}
          onDiscard={(deleteFiles) => void discard(deleteFiles)}
          onKeep={() => setConfirming(false)}
        />
      ) : (
        <>
          <DisabledReason reason={reason} look="primary" onClick={() => void resume()}>
            Continue this draft
          </DisabledReason>
          <DisabledReason reason={reason} look="quiet" onClick={() => setConfirming(true)}>
            {written.length > 0 && !committed ? "Delete" : "Discard"}
          </DisabledReason>
        </>
      )}
      {late && <p className="plan-fine">The conversation did not start. Please try again.</p>}
      <CommandStatus status={status} />
    </div>
  );
}

function DraftMessages({ messages }: { messages: string[] }) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className="kickoff-draft__messages">
      <h2 id={headingId} className="plan-section-title">
        Your messages
      </h2>
      {messages.length === 0 ? (
        <p className="kickoff-muted">Nothing typed yet</p>
      ) : (
        <ol className="kickoff-draft__list">
          {messages.map((text, index) => (
            <li key={`${index}:${text}`} className="whitespace-pre-wrap">
              <Untrusted text={text} />
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

function DraftShape({ detail }: { detail: KickoffDraftDetail }) {
  const { draft, shape } = detail;
  return (
    <div className="kickoff-shape kickoff-draft__shape font-sans">
      <ProblemRow problem={shape?.problem || draft.problem} />
      <DecisionsRow decisions={shape?.decisions ?? []} />
      <QuestionsRow questions={shape?.questions ?? []} />
    </div>
  );
}

/**
 * One short document in the kickoff's page grid: its head where the conversation's head sits, the
 * way on, then what was settled and what the user typed.
 */
function DraftBody({ detail }: { detail: KickoffDraftDetail }) {
  const headingId = useId();
  const { draft } = detail;
  const kind = KIND_WORD[draft.size];
  return (
    <div className="kickoff-page kickoff-draft" data-state="draft">
      <section aria-labelledby={headingId} className="kickoff-main">
        <header className="kickoff-title">
          <p className="plan-eyebrow">{kind}</p>
          <div className="kickoff-title__row">
            <h1 id={headingId} className="plan-page-title">
              <Untrusted text={draftTitle(draft)} />
            </h1>
            <span className="kickoff-pill plan-status">
              <span aria-hidden="true" className="kickoff-pill__glyph">
                ○
              </span>
              Not running
            </span>
          </div>
        </header>
        <DraftActions detail={detail} />
        <DraftShape detail={detail} />
        <DraftMessages messages={detail.messages} />
      </section>
    </div>
  );
}

/**
 * `/new?session=<id>` for a kickoff that is not running: what was settled and what the user typed,
 * read-only, with the two ways on. A running kickoff shows its conversation instead
 * (`KickoffRoute`).
 */
export function DraftView({ id }: { id: string }) {
  const load = useDraftDetail(id);
  if (load.status === "loading") return <LoadState state="loading" title="Opening the draft" />;
  if (load.status === "ready" && load.detail.draft.live) {
    // The server runs it; its conversation arrives with the next snapshot.
    return <LoadState state="loading" title="Opening the conversation" />;
  }
  if (load.status === "ready") return <DraftBody detail={load.detail} />;
  return (
    <LoadState
      state={load.status === "missing" ? "not_found" : "error"}
      title={load.status === "missing" ? "That draft is gone" : "The draft did not load"}
      message={load.status === "error" ? load.message : undefined}
    >
      <Link to="/new" data-look="secondary" className="plan-button">
        Start new work
      </Link>
    </LoadState>
  );
}
