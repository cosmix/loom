// The two frames a session that is no room arrives in, for tests that play them.
import fixture from "@/plan/api/fixtures/chat-snapshot.json";

const SESSION_ID = fixture.session.id;

export function sessionSnapshotFrame<T>(snapshot: T, sessionId: string = SESSION_ID) {
  return { frame: "session_snapshot" as const, session_id: sessionId, snapshot };
}

export function sessionDeltaFrame<T>(delta: T, sessionId: string = SESSION_ID) {
  return { frame: "session" as const, session_id: sessionId, delta };
}
