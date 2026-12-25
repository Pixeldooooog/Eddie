import { expect, test } from "bun:test";
import { summarize, worksheet } from "../experience.js";

test("AG-1 Codex acceptance cannot inherit a Claude worksheet or skip selected-diff checks", () => {
  expect(() => summarize("codex", worksheet("claude"))).toThrow();
  const sheet = worksheet("codex");
  expect(summarize("codex", sheet).untested).toBe(17);
  sheet.checks.selectedDiffOnly = "blocked";
  expect(summarize("codex", sheet)).toMatchObject({ blocked: 1, complete: false });
});
