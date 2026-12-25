import { expect, test } from "bun:test";
import sample from "./example.json" with { type: "json" };
import { events, hit, page } from "./index.js";

test("WS-2 visibility and page bounds", () => {
  expect(page(sample)).toBe(true);
  expect(page({ ...sample, offset: 1 })).toBe(false);
  expect(events({ sequence: -1, changed: [], overflow: false })).toBe(false);
  expect(hit({ path: "src/a", line: 0, column: 2, end: 1, text: "a", source: "disk" })).toBe(false);
});
