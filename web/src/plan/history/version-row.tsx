import { useAtomValue } from "jotai/react";

import { Untrusted } from "@/plan/chat/visible-controls";
import { presenceByFeatureAtom } from "@/plan/live/presence-atoms";
import { PresenceAvatar } from "@/plan/live/presence-bar";
import { shortSha } from "@/plan/review/changed-since-parts";
import { SettleGlyph } from "@/plan/trace/settle-glyph";

import type { AuthorView, Person, VersionKind, VersionView } from "./api";

export const VERSION_KIND_LABELS: Record<VersionKind, string> = {
  edit: "Edit",
  claude_turn: "Claude turn",
  settle: "Settle",
  restore: "Restore",
  repository_change: "Repository change",
  commit: "Commit",
};

const versionTime = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "medium",
});

function versionKind(version: VersionView): string {
  if (version.settled !== undefined) return version.settled ? "Settled" : "Unsettled";
  return VERSION_KIND_LABELS[version.kind];
}

export function versionLabel(version: VersionView): string {
  return `${versionKind(version)} · ${versionTime.format(version.made_at)}`;
}

export function authorPeople(author: AuthorView): Person[] {
  switch (author.kind) {
    case "person":
      return [author];
    case "claude":
      return author.asker ? [author.asker] : [];
    case "suggestion":
      return [author.suggester, author.accepted_by];
    case "repository":
      return [];
  }
}

function PersonCredit({ person, feature }: { person: Person; feature: string }) {
  const present = useAtomValue(presenceByFeatureAtom).get(feature);
  const avatar = present?.find((entry) => entry.person === person.id)?.avatar;
  return (
    <span className="history-credit">
      <PresenceAvatar
        feature={feature}
        personId={person.id}
        name={person.name}
        avatar={avatar}
        size={20}
      />
      <Untrusted text={person.name} />
    </span>
  );
}

function Contribution({ author, feature }: { author: AuthorView; feature: string }) {
  switch (author.kind) {
    case "person":
      return <PersonCredit person={author} feature={feature} />;
    case "claude":
      return (
        <span className="history-credit">
          <PresenceAvatar feature={feature} personId="" name="Claude" size={20} />
          <span>
            Claude <Untrusted text={`· Chat ${author.chat}`} />
          </span>
        </span>
      );
    case "suggestion":
      return (
        <>
          <span className="history-credit">
            Suggested by <PersonCredit person={author.suggester} feature={feature} />
          </span>
          <span className="history-credit">
            Accepted by <PersonCredit person={author.accepted_by} feature={feature} />
          </span>
        </>
      );
    case "repository":
      return author.name ? <Untrusted text={author.name} /> : null;
  }
}

function VersionCredits({ feature, version }: { feature: string; version: VersionView }) {
  const people = version.people.filter(
    ({ author }) => author.kind !== "repository" || author.name !== version.commit?.author,
  );
  const hasClaude = people.some(({ author }) => author.kind === "claude");
  const asker = people.some(({ role }) => role === "asker")
    ? undefined
    : people.flatMap(({ author }) =>
        author.kind === "claude" && author.asker ? [author.asker] : [],
      )[0];
  if (!people.length && !version.chat) return null;

  return (
    <span className="history-credits">
      {people.map(({ author, role }, index) => (
        <span key={`${role}-${index}`} className="history-credit">
          {role === "asker" && "Asked by"}
          <Contribution author={author} feature={feature} />
        </span>
      ))}
      {!hasClaude && version.chat && (
        <Contribution author={{ kind: "claude", chat: version.chat }} feature={feature} />
      )}
      {asker && (
        <span className="history-credit">
          Asked by <PersonCredit person={asker} feature={feature} />
        </span>
      )}
    </span>
  );
}

export function VersionRow({ feature, version }: { feature: string; version: VersionView }) {
  const { added, removed, made_at, commit, restored, settled } = version;
  return (
    <span className="history-version">
      <span className="history-version-meta">
        <span className="history-kind">
          {settled !== undefined && <SettleGlyph state={settled ? "settled" : "draft"} />}
          {restored ? (
            <span>
              Restore from{" "}
              <code>
                <Untrusted text={shortSha(restored.version)} />
              </code>
              {restored.block && " · one block"}
            </span>
          ) : (
            versionKind(version)
          )}
        </span>
        <time dateTime={new Date(made_at).toISOString()}>{versionTime.format(made_at)}</time>
        <span className="history-counts">
          <span className="sr-only">
            {added} lines added, {removed} lines removed
          </span>
          <span aria-hidden="true">+{added}</span>
          <span aria-hidden="true">−{removed}</span>
        </span>
      </span>
      <VersionCredits feature={feature} version={version} />
      {commit && (
        <span className="history-commit">
          <code>
            <Untrusted text={commit.short_id} />
          </code>
          <Untrusted text={commit.author} />
          <Untrusted text={commit.message} />
        </span>
      )}
    </span>
  );
}
