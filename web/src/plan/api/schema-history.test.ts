import { describe, expect, it } from "vitest";
import history from "./fixtures/history.json";
import {
  comparisonViewSchema,
  featureHistoryPageSchema,
  historyPageSchema,
  restorePreviewSchema,
  restoreReplySchema,
  restoreRequestSchema,
} from "@/plan/api/schema";

describe("history wire schemas", () => {
  it("test_parse_history_fixture", () => {
    expect(historyPageSchema.parse(history.history_page)).toEqual(history.history_page);
    expect(featureHistoryPageSchema.parse(history.feature_page)).toEqual(history.feature_page);
    expect(comparisonViewSchema.parse(history.comparison)).toEqual(history.comparison);
    expect(restorePreviewSchema.parse(history.restore_preview)).toEqual(history.restore_preview);
    expect(restoreRequestSchema.parse(history.restore_request)).toEqual(history.restore_request);
    expect(restoreReplySchema.parse(history.restore_reply)).toEqual(history.restore_reply);
  });
});
