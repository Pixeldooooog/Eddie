import { expect, test } from "bun:test";
import { parseName } from "../src/search/results.js";

test("R5 path suffix becomes a zero-based location without damaging colons", () => {
  expect(parseName("orders/handler.go:52")).toEqual({
    term: "orders/handler.go",
    line: 51,
    column: 0,
  });
  expect(parseName("src/a:b.ts:5:9")).toEqual({ term: "src/a:b.ts", line: 4, column: 8 });
  expect(parseName("src/data:0").term).toBe("src/data:0");
});
