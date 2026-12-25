import { expect, test } from "bun:test";
import sample from "./example.json" with { type: "json" };
import { located, output, panel, same } from "./index.js";

test("AG-1 panel and bounded output guards", () => {
  expect(panel(sample)).toBe(true);
  if (!panel(sample)) throw Error("fixture");
  expect(same(sample, { ...sample, ticket: { ...sample.ticket, generation: 4 } })).toBe(false);
  expect(same(sample, { ...sample, serial: 3 })).toBe(false);
  expect(output({ data: [-1], exited: false, code: null })).toBe(false);
  expect(located({ paths: ["src/file"], outside: false, line: 1, column: 0 })).toBe(true);
});
