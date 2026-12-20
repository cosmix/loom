import type { SessionView } from "@/plan/api/schema-chat";

export function composerBlock(
  session: SessionView | null,
  {
    stopping,
    readOnly,
    reviewerAlone = null,
  }: {
    stopping: boolean;
    readOnly: boolean;
    reviewerAlone?: "codex" | "agy" | null;
  },
): string | null {
  if (stopping) return "loom plan is stopping";
  if (session?.state === "ending") return "the chat is closing";
  if (reviewerAlone === "codex") return "Codex is reviewing; send when the next Claude step starts";
  if (reviewerAlone === "agy") return "Agy is reviewing; send when the next Claude step starts";
  if (readOnly) return "Read-only";
  return null;
}
