import { expect, test } from "bun:test";
import data from "./example.json" with { type: "json" };
import { receipt } from "./index.js";

test("RV-4 never render interrupted writes as complete", () => {
  const entries = data.entries.map(({ path, phase, saved }) => ({ path, phase, saved }));
  const { version, id, at } = data;
  const wire = { version, id, at, entries, complete: false };
  expect(receipt(wire)).toBe(true);
  expect(receipt({ ...wire, complete: true })).toBe(false);
  expect(receipt({ ...wire, entries: data.entries })).toBe(false);
  expect(receipt({ ...data, entries, complete: false })).toBe(false);
  expect(receipt({ ...wire, entries: [{ ...entries[0], saved: null }] })).toBe(false);
});
