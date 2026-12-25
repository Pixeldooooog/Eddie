import { expect, test } from "bun:test";
import type { Comparison, Item } from "../../../contracts/changes/index.js";
import { grouped } from "../src/changes/index.js";
import { allBlocks, response, selections } from "../src/changes/protocol.js";
import { BufferModel } from "../src/editor/model.js";

test("RV-1 restore mixed separators into an LF buffer, preserve disk mark and undo", () => {
  const model = new BufferModel("one\ntwo\n", "lf");
  model.restoreText("one\r\n二\rthree\n");
  expect(model.raw()).toBe("one\r\n二\rthree\n");
  model.accept(model.beginSave());
  expect(model.dirty).toBe(false);
  expect(model.undo("test")).toBe(true);
  expect(model.raw()).toBe("one\ntwo\n");
  expect(model.dirty).toBe(true);
  model.redo("test");
  expect(model.dirty).toBe(false);
});
test("RV-1 preserve file identity and selection indices after exclusions", () => {
  const item = (path: string): Item => ({
    path,
    kind: "modified",
    origin: "during",
    old: null,
    prior: true,
    reason: null,
  });
  const rows = ["a/shared.ts", "b/shared.ts", "main.ts"].map(item);
  expect([...grouped(rows).keys()]).toEqual(["a", "b", ""]);
  const plans: Comparison[] = rows.map(({ path }) => ({
    path,
    disk: null,
    parent: "parent",
    hunks: [
      { old: 2, new: 2, removed: "a", added: "b" },
      { old: 4, new: 4, removed: "d", added: "e" },
    ],
    reason: null,
    reversible: true,
  }));
  const keys = allBlocks(plans);
  keys.delete("0/0");
  keys.delete("2/0");
  keys.delete("2/1");
  expect(selections(plans, keys)).toEqual([
    { path: "a/shared.ts", hunks: [1] },
    { path: "b/shared.ts", hunks: [0, 1] },
  ]);
  expect(selections(plans, new Set())).toEqual([]);
});
test("RV-4 do not accept a partial receipt labeled successful", () => {
  const receipt = {
    id: "test",
    at: 1,
    version: 1,
    complete: false,
    entries: [{ path: "example", phase: "writing", saved: null }],
  };
  expect(response({ receipt, code: null })).toBe(false);
  expect(response({ receipt, code: "change.partial" })).toBe(true);
});

import { combine } from "../src/changes/merge.js";

test("RV-3 merge only selected local lines into disk text", () => {
  const diff = [
    { old: 0, new: 0, removed: "disk 🍎\r\n", added: "local\n" },
    { old: 2, new: 2, removed: "three", added: "三\n" },
  ];
  const disk = "disk 🍎\r\nsame\rthree";
  expect(combine(disk, diff, [1])).toBe("disk 🍎\r\nsame\r三\n");
  expect(combine(disk, diff, [0])).toBe("local\nsame\rthree");
  expect(() => combine("newer", diff, [0])).toThrow();
});
