import { useAtomValue } from "jotai/react";
import { Eye } from "lucide-react";

import type { LiveFollower, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";

import { NO_COLOUR, PersonTag, PresenceAvatar, RingedAvatar } from "./person-avatar";
import { followersAtom } from "./presence-atoms";
import { PersonTooltip } from "./presence-card";

import "./people-followers.css";

/** Faces the chip draws, then a count of the rest: it shares the cluster with a dozen controls. */
const FACES = 2;
/** A face in the chip is small, its ring drawn outside it (RingedAvatar); the list's are 28px. */
const FACE = 16;
const AVATAR = 28;

const PLURAL = new Intl.PluralRules();

/** A follower with a name; `entry` is their roster row, which holds their colour and picture. */
export type Follower = { person: string; name: string; entry?: LivePresenceEntry };

export type FollowerModel = {
  /** In the server's order: whoever began following first comes first. */
  named: readonly Follower[];
  /** Followers with no name yet (an open planner's visitor before they pick a nickname). */
  others: number;
};

/**
 * Each follower the server sent is a person, found in the roster by id for their colour, picture
 * and current name. A follower with a blank name and no named roster row is counted in `others`:
 * a person id is never shown.
 */
export function followerModel(
  followers: readonly LiveFollower[],
  roster: readonly LivePresenceEntry[],
): FollowerModel {
  const named: Follower[] = [];
  let others = 0;
  for (const { person, name } of followers) {
    const entry = roster.find((row) => !row.claude && row.person === person);
    const shown = entry && entry.name.trim() !== "" ? entry.name : name;
    if (shown.trim() === "") others += 1;
    else named.push({ person, name: shown, entry });
  }
  return { named, others };
}

function otherWord(count: number): string {
  return PLURAL.select(count) === "one" ? "other" : "others";
}

/** The pill's accessible name, and the popover's wording: "Dana is following you" for one. */
function followersLabel({ named, others }: FollowerModel): string {
  const count = named.length + others;
  if (count === 1)
    return `${named[0] ? visibleControls(named[0].name) : "Someone"} is following you`;
  const list = named.map(({ name }) => visibleControls(name)).join(", ");
  if (list === "") return `${count} people following you`;
  const rest = others > 0 ? ` and ${others} ${otherWord(others)}` : "";
  return `${count} people following you: ${list}${rest}`;
}

function FollowerAvatar({
  feature,
  follower,
  size,
}: {
  feature: string;
  follower: Follower;
  size: number;
}) {
  const { person, name, entry } = follower;
  // Without a roster row (just left, or the list has not caught up) the avatar takes the colour
  // last known for the person, or one derived from the name.
  return (
    <PresenceAvatar
      feature={feature}
      personId={person}
      name={name}
      avatar={entry?.avatar}
      size={size}
      away={entry?.away}
    />
  );
}

function UnnamedAvatar({ size }: { size: number }) {
  return <RingedAvatar person={{ id: "", display_name: "" }} colour={NO_COLOUR} size={size} />;
}

/** What hover and focus show: who follows you, one row each, then a count of those unnamed. */
function FollowersList({ feature, model }: { feature: string; model: FollowerModel }) {
  const { named, others } = model;
  if (named.length + others === 1) {
    const [only] = named;
    return (
      <PersonTag
        size="row"
        avatar={
          only ? (
            <FollowerAvatar feature={feature} follower={only} size={AVATAR} />
          ) : (
            <UnnamedAvatar size={AVATAR} />
          )
        }
        name={
          <>
            {only ? <Untrusted text={only.name} /> : "Someone"}{" "}
            <span className="people-followers-verb">is following you</span>
          </>
        }
      />
    );
  }
  const rest = named.length > 0 ? `${others} ${otherWord(others)}` : `${others} people`;
  return (
    <>
      <p className="people-followers-head">Following you</p>
      <ul role="list" className="people-followers-list">
        {named.map((follower) => (
          <li key={follower.person}>
            <PersonTag
              size="row"
              avatar={<FollowerAvatar feature={feature} follower={follower} size={AVATAR} />}
              name={follower.name}
            />
          </li>
        ))}
        {others > 0 && <li className="people-followers-rest">{rest}</li>}
      </ul>
    </>
  );
}

/** The chip's faces: up to `FACES`, then "+N" for the rest. */
function FollowerStack({ feature, model }: { feature: string; model: FollowerModel }) {
  const total = model.named.length + model.others;
  const shown = Math.min(total, FACES);
  const faces = [
    ...model.named.map((follower) => ({ key: follower.person, follower })),
    ...Array.from({ length: model.others }, (_, index) => ({ key: `?${index}`, follower: null })),
  ].slice(0, shown);
  return (
    <span className="people-followers-stack" aria-hidden="true">
      {faces.map(({ key, follower }) => (
        <span key={key} className="people-followers-face">
          {follower ? (
            <FollowerAvatar feature={feature} follower={follower} size={FACE} />
          ) : (
            <UnnamedAvatar size={FACE} />
          )}
        </span>
      ))}
      {total > shown && <span className="people-followers-more">+{total - shown}</span>}
    </span>
  );
}

/**
 * Who follows you here, drawn beside the avatars of the people present: an eye, the followers'
 * faces (each ringed in their colour) and a count past two. The words are the group's name, never
 * drawn. Hover and focus list them by name. The chip takes focus only so that the list reaches a
 * keyboard; it has no action, so it is a labelled group, and `PersonTooltip` keeps the list out of
 * its description (the label already says it).
 */
export function Followers({
  feature,
  roster,
}: {
  feature: string;
  roster: readonly LivePresenceEntry[];
}) {
  const { followers } = useAtomValue(followersAtom);
  const model = followerModel(followers, roster);
  if (model.named.length + model.others === 0) return null;
  return (
    <PersonTooltip content={<FollowersList feature={feature} model={model} />}>
      <span
        role="group"
        aria-label={followersLabel(model)}
        className="people-followers"
        tabIndex={0}
      >
        <Eye aria-hidden="true" />
        <FollowerStack feature={feature} model={model} />
      </span>
    </PersonTooltip>
  );
}
