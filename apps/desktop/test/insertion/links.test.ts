import { expect, test } from "bun:test";
import { candidates } from "../../src/terminal/links.js";

function path(text: string) {
  let i = 0;
  return candidates(
    Array.from(text, (c) => {
      const width = c.charCodeAt(0) > 127 ? 2 : 1;
      const x = (i % 26) + 1,
        y = Math.floor(i / 26) + 1;
      i += width;
      return { x, y, text: c, width };
    }),
  );
}
test("AW-3 wrapped wide cells, quoted spaces, same path suffix and URL exclusions", () => {
  const items = path('中文🍎 src/api/main.ts:23:7 "资料/带 空格.ts":21-24 ./x.go#L7');
  expect(items.map((x) => [x.path, x.line, x.column])).toEqual([
    ["src/api/main.ts", 22, 6],
    ["资料/带 空格.ts", 20, 0],
    ["./x.go", 6, 0],
  ]);
  expect(items[0]?.range.start.x).toBe(8);
  expect(items[1]?.range.end.y).toBeGreaterThan(1);
  expect(path("https://example.org/path.ts:9 file:///hidden.go:2")).toBeEmpty();
  expect(path(" ../lib/a.rs:6-3")).toBeEmpty();
  expect(path("(/tmp/project/test.sql:5)")[0]?.path).toBe("/tmp/project/test.sql");
  expect(path(`${"a".repeat(4097)}.ts`)).toBeEmpty();
});
