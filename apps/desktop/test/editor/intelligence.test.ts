import { expect, test } from "bun:test";
import { EditorState } from "@codemirror/state";
import { answer, diagnostics } from "../../../../contracts/languages/index.js";
import { replacement } from "../../src/intelligence/complete.js";
import { connectionSummary, Lane } from "../../src/intelligence/session.js";

test("LS-4 only insert plain completion at a valid UTF-16 caret or explicit replacement", () => {
  const state = EditorState.create({ doc: "🍎 foo", selection: { anchor: 6 } });
  const item = { label: "foobar", text: "foobar", span: null, detail: "" };
  const response = {
    generation: 1,
    version: 0,
    hover: "",
    choices: [item],
    locations: [],
    skipped: 0,
  };
  expect(answer(response)).toBeTrue();
  expect(answer({ ...response, choices: [{ ...item, text: "line\nbreak" }] })).toBeFalse();
  expect(state.update({ changes: replacement(state, item) }).state.doc.toString()).toBe(
    "🍎 foobar",
  );
  const span = { start: { line: 0, utf16: 3 }, end: { line: 0, utf16: 6 } };
  expect(replacement(state, { ...item, span }).from).toBe(3);
  for (const start of [
    { line: 0, utf16: 1 },
    { line: 1, utf16: 1 },
    { line: 0, utf16: 8 },
  ]) {
    expect(() => replacement(state, { ...item, span: { ...span, start } })).toThrow();
  }
});
test("LS-4 mismatched diagnostics are invalid, absence remains separate from a clean report", () => {
  const base = { generation: 2, version: 3, pull: false, unversioned: false };
  const here = { line: 0, utf16: 2 };
  const item = {
    message: "issue",
    severity: 2,
    documentVersion: 3,
    target: { label: "go", path: "src/a.go", start: here, end: here },
  };
  for (const items of [[], null, [item]]) expect(diagnostics({ ...base, items })).toBeTrue();
  expect(diagnostics({ ...base, items: [{ ...item, documentVersion: 1 }] })).toBeFalse();
});
test("LS-3 requests stay ordered across failure and bounded backpressure", async () => {
  const queue = new Lane(),
    observed: number[] = [];
  let release = () => {};
  const hold = new Promise<void>((done) => {
    release = done;
  });
  const calls = Array.from({ length: 12 }, (_, i) =>
    queue.push(async () => {
      if (!i) await hold;
      observed.push(i);
      if (i === 4) throw Error("fixture");
    }),
  );
  expect(queue.busy).toBeTrue();
  await expect(queue.push(async () => {})).rejects.toBe("service.busy");
  release();
  const results = await Promise.allSettled(calls);
  expect(results.filter((r) => r.status === "rejected")).toHaveLength(1);
  expect(observed).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
  expect(queue.busy).toBeFalse();
});

import { proposal } from "../../src/intelligence/edits.js";

test("LS-5 only review recognized replies with valid option identifiers and complete version checks", () => {
  const reply = (result: unknown) => proposal({ generation: 1, version: 4, result });
  expect(
    reply({ kind: "options", items: [{ id: "a".repeat(64), title: "change" }], skipped: 0 }),
  ).toBeTrue();
  expect(
    reply({ kind: "options", items: [{ id: "askServerToRun", title: "command" }], skipped: 1 }),
  ).toBeFalse();
  expect(reply({ kind: "command", command: "file" })).toBeFalse();
  const plan = {
    id: "id",
    version: 1,
    items: [{ path: "a.go", parent: "", disk: null, hunks: [], reversible: true, reason: null }],
  };
  expect(
    reply({ kind: "review", plan, checked: [{ path: "a.go", stamp: "a", version: -1 }] }),
  ).toBeFalse();
  expect(
    reply({ kind: "review", plan, checked: [{ path: "a.go", stamp: "a", version: 0 }] }),
  ).toBeTrue();
});

test("R22 inspection reports access, connection and sanitized failure without guessing index progress", () => {
  expect(connectionSummary(undefined, false, false)).toContain("打开项目目录");
  expect(connectionSummary(false, false, false)).toContain("未信任");
  expect(connectionSummary(true, false, true)).toContain("连接中");
  const report = connectionSummary(true, true, false, "service.timeout");
  expect(report).toContain("已连接");
  expect(report).toContain("服务未在限定时间内响应");
  expect(report).toContain("未知");
  expect(connectionSummary(true, false, false, "secret/path")).not.toContain("secret");
});
