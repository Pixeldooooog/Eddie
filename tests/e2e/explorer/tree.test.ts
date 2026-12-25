import { expect, test } from "bun:test";
import { openMode, TreeCursor, visibleRows } from "../../../apps/desktop/src/explorer/model.js";

test("WS-2 filter restores the keyboard focus anchor and scroll, range selection stays ordered", () => {
  const tree = new TreeCursor();
  const keys = ["one", "two", "three", "four"];
  tree.replace(keys);
  tree.select("two");
  tree.move(2, true);
  expect([...tree.selected]).toEqual(["two", "three", "four"]);
  tree.filter("th", 94);
  tree.replace(["three"]);
  expect(tree.focus).toBe("three");
  tree.filter("t", 0);
  expect(tree.filter("", 0)).toBe(94);
  tree.replace(keys);
  expect(tree.focus).toBe("four");
  expect([...tree.selected]).toEqual(["two", "three", "four"]);
  tree.move(-2, true);
  expect([...tree.selected]).toEqual(["two"]);
});
test("R26 arrows preview without focus theft, Enter and double click pin", () => {
  const tree = new TreeCursor();
  tree.replace(["a", "b", "c"]);
  expect(tree.move(-1)).toBe("a");
  expect(tree.move(1)).toBe("b");
  expect(openMode("arrow", "file")).toEqual({ pin: false, focus: false });
  expect(openMode("single", "file")).toEqual({ pin: false, focus: false });
  expect(openMode("double", "file")).toEqual({ pin: true, focus: true });
  expect(openMode("enter", "file")).toEqual({ pin: true, focus: true });
  expect(openMode("enter", "directory")).toBeNull();
  tree.replace(["a", "c"]);
  expect(tree.focus).toBe("c");
});
test("WS-2 scroll work stays bounded at 100000 rows", () => {
  const [start, end] = visibleRows(100000, 2100000, 500, 24);
  expect(start).toBeLessThan(87500);
  expect(end).toBeGreaterThan(87500);
  expect(end - start).toBeLessThan(60);
  expect(visibleRows(2, 0, 900, 24)).toEqual([0, 2]);
});
