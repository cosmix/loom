import { expect, it } from "vitest";
import {
  featuresViewSchema,
  levelsViewSchema,
  peopleViewSchema,
  rolesViewSchema,
  serverInfoSchema,
  socketMessageSchema,
} from "../schema";
import features from "./features-hosted.json";
import levelChanged from "./level-changed.json";
import levels from "./levels.json";
import membersChanged from "./members-changed.json";
import membershipChanged from "./membership-changed.json";
import people from "./people.json";
import roles from "./roles.json";
import hostedServer from "./server-info-hosted.json";

it.each([
  ["roles", rolesViewSchema, roles],
  ["people", peopleViewSchema, people],
  ["levels", levelsViewSchema, levels],
  ["hosted features", featuresViewSchema, features],
  ["membership_changed", socketMessageSchema, membershipChanged],
  ["members_changed", socketMessageSchema, membersChanged],
  ["level_changed", socketMessageSchema, levelChanged],
] as const)("parses %s and rejects unknown fields", (_name, schema, fixture) => {
  expect(schema.parse(fixture)).toEqual(fixture);
  expect(schema.safeParse({ ...fixture, extra: true }).success).toBe(false);
});

it("accepts a solo feature without a role", () => {
  const { role: _role, ...solo } = features.features[0]!;
  const fixture = { ...features, features: [solo] };
  expect(featuresViewSchema.parse(fixture)).toEqual(fixture);
});

it("preserves the planner level and identity matching setting", () => {
  const hosted = { ...hostedServer.hosted, level: "superowner", email_identifies: false };
  const fixture = { ...hostedServer, hosted };
  expect(serverInfoSchema.parse(fixture)).toEqual(fixture);
});
