import { expect, test } from "bun:test";
import { describe, receive } from "../commands/index.js";
import example from "./example.json" with { type: "json" };
import { active, workspace } from "./index.js";

test("WS-1 accepts the shared fixture and rejects stale envelopes", () => {
  const value: unknown = example;
  if (!workspace(value) || !value.roots[0]) throw Error("invalid");
  const t = value.roots[0].ticket;
  expect(active(value, t)).toBe(true);
  expect(active(value, { ...t, token: "replaced" })).toBe(false);
  expect(workspace({ ...value, version: 2 })).toBe(false);
  expect(workspace({ ...value, roots: [...value.roots, ...value.roots] })).toBe(false);
  expect(() =>
    receive({ version: 1, generation: 1, effect: "read", value }, 2, "read", workspace),
  ).toThrow();
  expect(describe("private path")).not.toContain("private");
});
