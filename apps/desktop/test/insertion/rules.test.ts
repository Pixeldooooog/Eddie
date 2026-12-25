import { expect, test } from "bun:test";
import fixture from "../../../../contracts/panels/example.json" with { type: "json" };
import { panel } from "../../../../contracts/panels/index.js";
import { clean, options, prepare, rangeOf, reference } from "../../src/context/rules.js";

test("AW-2 multiline and terminal controls keep content, never return", () => {
  const raw = "📜订单\r\n\tok\u001b[201~!\u0000\u0085\u2029\r";
  expect(clean(raw)).toBe("📜订单\n\tok[201~!");
  if (!panel(fixture)) throw Error("fixture");
  const sample = fixture;
  const payload = { source: "selection" as const, text: raw, references: [] };
  expect(() => prepare(payload, sample, sample, false)).toThrow();
  const plan = prepare(payload, sample, sample, true);
  expect(plan.request.text).toBe(clean(raw));
  expect(plan.request).not.toHaveProperty("submit");
  expect(plan.changed).toBeTrue();
  expect(() => prepare({ ...payload, text: "🍎".repeat(4097) }, sample, sample, true)).toThrow();
  expect(prepare({ ...payload, text: "莓".repeat(1500) }, sample, sample, true).long).toBeTrue();
  expect(
    prepare({ ...payload, text: "API_KEY=synthetic-1234" }, sample, sample, true).sensitive,
  ).toBeTrue();
});
test("AW-2 explicit unsaved choice and a range ending at next-line column zero", () => {
  expect(options(true, true)).toEqual(["保存后插入路径", "插入选中正文"]);
  expect(options(true, false)).toEqual(["插入选中正文"]);
  expect(rangeOf({ start: { line: 8, utf16: 2 }, end: { line: 11, utf16: 0 } })).toEqual({
    start: 9,
    end: 11,
  });
});
test("AW-5 distinguish duplicate file names, reject escaped paths and stale panels", () => {
  if (!panel(fixture)) throw Error("fixture");
  const sample = fixture;
  const files = ["api/order.go", "archive/order.go"].map((x) => reference(x, false));
  const body = { source: "tree" as const, references: files, text: null };
  expect(prepare(body, sample, sample, false).preview).toBe("api/order.go archive/order.go");
  const env = reference("private/.env.local", false);
  expect(prepare({ ...body, references: [env] }, sample, sample, false).sensitive).toBeTrue();
  for (const x of ["../order.go", "foo/../a", "/tmp/file", "x\ny", "x\u202e.ts", "a\\b"])
    expect(() => reference(x, false)).toThrow();
  expect(() => prepare(body, sample, { ...sample, id: "other" }, false)).toThrow();
  expect(() => prepare(body, sample, undefined, false)).toThrow();
  expect(() =>
    prepare(body, sample, { ...sample, ticket: { ...sample.ticket, token: "old" } }, false),
  ).toThrow();
});
