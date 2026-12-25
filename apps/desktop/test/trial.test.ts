import { expect, test } from "bun:test";
import { chmodSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EditorState } from "@codemirror/state";
import { generate } from "../../../benchmarks/fixtures/generate.js";
import { git } from "../../../benchmarks/fixtures/projects.js";
import { paste } from "../../../tests/live/ui/input.js";
import { changes, lineDiff } from "../src/diff.js";
import { type Cell, linkSpans, locate } from "../src/links.js";
import { capture, type Files, position, validateSnapshot } from "../src/sample.js";

const handler = "api/orders/handler.go";
const service = "api/orders/service.go";
const paths = [handler, service, "api/users/service.go", "资料/带 空格.ts"];
const root = "/tmp/eddie mock/S7/shop";

test("T114 I1 / AW-2 uses the real S7 document, excludes the final column-zero line, never sends Return", () => {
  const dir = mkdtempSync(join(tmpdir(), "eddie-ranges-"));
  const shop = join(dir, "S7/shop");
  try {
    generate(dir, "S7");
    const source = readFileSync(join(shop, handler), "utf8");
    const { doc } = EditorState.create({ doc: source });
    const start = doc.line(42).from;
    const end = doc.line(62).from;
    const state = EditorState.create({ doc, selection: { anchor: end, head: start } });
    const selection = capture(handler, state);
    expect(selection?.reference).toBe("api/orders/handler.go:42-61");
    expect(selection?.text).toBe(source.slice(start, end));
    expect(selection?.text.endsWith("}\n")).toBe(true);
    expect(paste(selection?.reference ?? "", false)).toEqual({
      type: "paste",
      text: "api/orders/handler.go:42-61",
      bracketed: false,
    });
    expect(() => paste(selection?.text ?? "", false)).toThrow("paste.mode");
    expect(paste(selection?.text ?? "", true)).toEqual({
      type: "paste",
      text: source.slice(start, end),
      bracketed: true,
    });
    const baseline = readFileSync(join(shop, service), "utf8");
    const head = git(shop, "show", `HEAD:${service}`);
    const index = git(shop, "show", `:${service}`);
    const initial = { [service]: baseline, [handler]: source, "untracked.md": "local\n" };
    const later = { ...initial, [handler]: source.replace("基线订单", "外部订单") };
    const groups = changes(initial, later, { head, index });
    expect(groups.existing.map((x) => x.path)).toEqual([service, service, "untracked.md"]);
    expect(groups.existing.map((x) => x.after)).toEqual([index, baseline, "local\n"]);
    expect(groups.since.map((x) => x.path)).toEqual([handler]);
    expect(
      lineDiff(source, later[handler])
        .filter((row) => row.sign !== " ")
        .map((row) => [row.sign, row.old, row.next]),
    ).toEqual([
      ["-", 52, null],
      ["+", null, 52],
    ]);
    expect(readFileSync(join(shop, handler), "utf8")).toBe(source);
    expect(git(shop, "status", "--porcelain=v1")).toBe(
      "MM api/orders/service.go\n?? untracked.md\n",
    );
  } finally {
    chmodSync(join(shop, "restricted"), 0o700);
    rmSync(dir, { recursive: true, force: true });
  }
});
test("T114 WS-4 / AW-2 keeps UTF-16 ranges, rejects invalid targets and empty selections", () => {
  const empty = EditorState.create({ doc: "订单🍎\r\nok\r\n" });
  expect(capture(handler, empty)).toBeNull();
  expect(position(empty.doc, 2, 2)).toBe(6);
  expect(position(empty.doc, 1, 4)).toBeNull();
  for (const line of [0, -1, 1.5, 4, Number.NaN]) expect(position(empty.doc, line, 1)).toBeNull();
  const one = empty.update({ selection: { anchor: 2, head: 4 } }).state;
  expect(capture("资料/带 空格.ts", one)).toEqual({ reference: "资料/带 空格.ts:1", text: "🍎" });
  expect(
    capture(handler, empty.update({ selection: { anchor: 4, head: 5 } }).state)?.reference,
  ).toBe(`${handler}:1`);
});

test("T114 AW-3 resolves only known paths and explicitly disambiguates twins", () => {
  const files: Files = Object.fromEntries(paths.map((p) => [p, "text"]));
  expect(locate("service.go", files, root)).toEqual([service, "api/users/service.go"]);
  for (const path of [handler, `./${handler}`, `${root}/${handler}`])
    expect(locate(path, files, root)).toEqual([handler]);
  for (const bad of [
    `../${handler}`,
    "links/handler.go",
    `../../other/${handler}`,
    ".env.example",
    `file://${root}/${handler}`,
    `/outside/${handler}`,
    "evil/service.go",
    `foo/../${handler}`,
  ])
    expect(locate(bad, files, root)).toEqual([]);
  expect(locate(handler, { ...files, [handler]: null }, root)).toEqual([]);
});

function cells(text: string, width = 200): Cell[] {
  let x = 1,
    y = 1;
  return Array.from(text, (char) => {
    const count = /[\u4e00-\u9fa5]|🍎/u.test(char) ? 2 : 1;
    if (x + count - 1 > width) {
      x = 1;
      y++;
    }
    const result = { text: char, x, y, width: count };
    x += count;
    return result;
  });
}
test("T114 I3 / AG-3 uses cell coordinates for wide text, wraps and Markdown", () => {
  const files = Object.fromEntries(paths.map((p) => [p, ""]));
  const hits = linkSpans(
    cells("中文 🍎 `api/orders/handler.go:52:5`，资料/带 空格.ts:1", 21),
    files,
    root,
  );
  expect(hits.map((x) => [x.text, x.line, x.column])).toEqual([
    [`${handler}:52:5`, 52, 5],
    ["资料/带 空格.ts:1", 1, 1],
  ]);
  expect(hits[0]?.range.start).toEqual({ x: 10, y: 1 });
  expect(hits[0]?.range.end.y).toBe(2);
  expect(
    linkSpans(cells(`service.go:2  ${root}/${handler}:42-61`), files, root).map((x) => x.paths),
  ).toEqual([[service, "api/users/service.go"], [handler]]);
  for (const bad of [
    `../${handler}:1`,
    "links/handler.go:52",
    `https://host/${handler}:52`,
    `x${handler}:52`,
    `${handler}:0`,
    `${handler}:52:0`,
    `${handler}:1oops`,
    `${handler}:4-1`,
    `/tmp/${handler}`,
    `${handler}.bak:52`,
    `../other/${handler}:52`,
    "orders/service.go:2",
  ]) {
    expect(linkSpans(cells(bad), files, root)).toEqual([]);
  }
});
test("T114 RV-2 marks deletions and never assigns authorship", () => {
  const before = { [service]: "a\n", [handler]: "b\n", "untracked.md": "c" };
  const after = { ...before, [handler]: null, [service]: "z\n" };
  const result = changes(before, after, { head: "", index: "a" });
  expect(result.since).toHaveLength(2);
  expect(result.since.find((x) => x.path === handler)?.after).toBeNull();
  expect(changes(before, before, { head: "", index: "a" }).since).toHaveLength(0);
});
test("T114 RV-1 shows separate insertions, CRLF, final newline and empty files", () => {
  const pairs = [
    ["a\nb\nc\nd\n", "z\nb\nc\ny\n"],
    ["", ""],
    ["a", "a\n"],
    ["a\r\nb\r\n", "a\nb\r\n"],
    ["🍎\n", ""],
    ["\n\n", "\n"],
    ["same\n", "same\n"],
  ];
  for (const [before = "", after = ""] of pairs) {
    const rows = lineDiff(before, after);
    expect(
      rows
        .filter((r) => r.sign !== "+")
        .map((r) => r.raw)
        .join(""),
    ).toBe(before);
    expect(
      rows
        .filter((r) => r.sign !== "-")
        .map((r) => r.raw)
        .join(""),
    ).toBe(after);
    if (before !== after) expect(rows.some((r) => r.sign !== " ")).toBe(true);
  }
  expect(() => lineDiff("a\n".repeat(513), "x")).toThrow();
});
test("T114 WS-1 / WS-4 refuses malformed snapshots before replacing a view", () => {
  const initial = { [handler]: "test", [service]: "test" };
  expect(validateSnapshot(initial, [handler, service])).toEqual(initial);
  for (const data of [
    null,
    [],
    { [handler]: false },
    { ...initial, [handler]: "x\0" },
    { ...initial, [handler]: "x".repeat(65537) },
    { ...initial, "../other": "x" },
    { ...initial, [handler]: "x\n".repeat(513) },
  ]) {
    expect(() => validateSnapshot(data, [handler, service])).toThrow();
  }
});
