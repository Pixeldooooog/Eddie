import { expect, test } from "bun:test";
import { prepare } from "../../../apps/desktop/src/context/rules.js";
import {
  diagnostic,
  selectedBlocks,
  snippet,
  summary,
} from "../../../apps/desktop/src/context/toolSources.js";
import panel from "../../../contracts/panels/example.json" with { type: "json" };
import type { Panel } from "../../../contracts/panels/index.js";
import bodies from "./selection.json" with { type: "json" };

test("R12 / R28 only explicit fields enter the four previews", () => {
  const path = "src/订单.go";
  const hidden = "NOT_SELECTED";
  const sample = {
    path,
    parent: hidden,
    disk: null,
    reversible: true,
    reason: hidden,
    hunks: [
      { old: 0, new: 0, removed: hidden, added: hidden },
      { old: 7, new: 9, removed: "return 7\r\n", added: "return 8\n" },
      { old: 20, new: 20, removed: hidden, added: hidden },
    ],
  };
  const items = [
    summary({
      hash: "0123456789abcdef0123456789abcdef01234567",
      author: hidden,
      at: 19,
      subject: "选中的提交",
    }),
    selectedBlocks(sample, [1]),
    diagnostic({
      documentVersion: 14,
      target: { path, label: hidden, start: { line: 7, utf16: 1 }, end: { line: 7, utf16: 2 } },
      severity: 1,
      message: "缺少参数",
    }),
    snippet("terminal", "only the selected line 🍎"),
  ];
  expect<unknown>(items).toEqual(bodies);
  expect(JSON.stringify(items)).not.toContain(hidden);
  expect(() => selectedBlocks(sample, [])).toThrow();
  expect(() => selectedBlocks(sample, [1, 1])).toThrow();
  expect(() => selectedBlocks(sample, [5])).toThrow();
  expect(() => snippet("terminal", "")).toThrow();
  const p = panel as Panel;
  for (const item of items) {
    const result = prepare(item, p, p, true);
    expect(result.preview).toBe(item.text as string);
    expect(result.preview).not.toContain("\r");
    expect(() => prepare(item, p, { ...p, id: "other" }, true)).toThrow();
  }
  const ctl = prepare(snippet("terminal", "abc\u001b[201~\r"), p, p, true);
  expect(ctl.changed).toBe(true);
  expect(ctl.preview).not.toContain("\u001b");
  expect(prepare(snippet("terminal", "password=not-real"), p, p, true).sensitive).toBe(true);
});
