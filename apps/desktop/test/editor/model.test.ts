import { expect, test } from "bun:test";
import { EditorState } from "@codemirror/state";
import { BufferModel, OpenGate, offsetAt, positionAt } from "../../src/editor/model.js";

test("WS-3 shared changes and undo with independent selections, UTF-16 and CRLF", () => {
  const model = new BufferModel("中文🐕\r\nsecond\r\n", "crLf");
  let a = EditorState.create({ doc: model.doc, selection: { anchor: 2 } });
  let b = EditorState.create({ doc: model.doc, selection: { anchor: 6 } });
  model.subscribe((event) => {
    if (event.source !== "a" || event.history) a = a.update({ changes: event.changes }).state;
    if (event.source !== "b" || event.history) b = b.update({ changes: event.changes }).state;
  });
  const tr = a.update({
    changes: { from: 2, insert: "订单" },
    selection: { anchor: 4 },
    userEvent: "input.type",
  });
  a = tr.state;
  model.apply("a", tr);
  expect(model.raw()).toBe("中文订单🐕\r\nsecond\r\n");
  expect(a.selection.main.head).toBe(4);
  expect(b.selection.main.head).toBe(8);
  expect(positionAt(b.doc, 6)).toEqual({ line: 0, utf16: 6 });
  expect(offsetAt(b.doc, { line: 0, utf16: 5 })).toBe(4);
  expect(model.undo("b")).toBe(true);
  expect(model.raw()).toBe("中文🐕\r\nsecond\r\n");
  expect(b.doc.eq(a.doc)).toBe(true);
  expect(model.dirty).toBe(false);
  expect(model.redo("a")).toBe(true);
  expect(model.version).toBe(3);
  expect(model.dirty).toBe(true);
});
test("WS-3 mixed endings survive middle replacement, undo and a late save", () => {
  const model = new BufferModel("a\r\nb\nc\rd", "mixed");
  const start = EditorState.create({ doc: model.doc });
  model.apply("a", start.update({ changes: { from: 2, to: 3, insert: "B" } }));
  const saved = model.checkpoint();
  model.apply("a", model.state.update({ changes: { from: 1, to: 4, insert: "\n" } }));
  expect(model.dirty).toBe(true);
  model.accept(saved);
  expect(model.dirty).toBe(true);
  model.undo("a");
  expect(model.raw()).toBe("a\r\nB\nc\rd");
  expect(model.dirty).toBe(false);
});
test("WS-4 composition holds outbound snapshots until commit and invalidates old opens", () => {
  const model = new BufferModel("订单", "lf");
  model.composition("a", true);
  model.apply("a", model.state.update({ changes: { from: 2, insert: "中" } }));
  expect(() => model.checkpoint()).toThrow();
  expect(model.version).toBe(0);
  model.composition("a", false);
  expect(model.version).toBe(1);
  expect(model.raw()).toBe("订单中");
  const gate = new OpenGate();
  const old = gate.begin("left");
  const right = gate.begin("right");
  const fresh = gate.begin("left");
  expect(gate.isCurrent(old)).toBe(false);
  expect(gate.isCurrent(right)).toBe(true);
  expect(gate.isCurrent(fresh)).toBe(true);
  gate.reset();
  expect(gate.isCurrent(right)).toBe(false);
});

test("WS-5 an explicit save breaks adjacent typing into two undo groups", () => {
  const model = new BufferModel("a", "lf");
  function type(value: string) {
    model.apply(
      "one",
      model.state.update({
        changes: { from: model.doc.length, insert: value },
        userEvent: "input.type",
      }),
    );
  }
  type("b");
  const started = model.beginSave();
  type("c");
  model.accept(started);
  expect(model.dirty).toBe(true);
  model.undo("one");
  expect(model.raw()).toBe("ab");
  expect(model.dirty).toBe(false);
});

test("WS-5 manual merge retains original line endings and a clean undo baseline", () => {
  const model = new BufferModel("disk\n", "lf", true);
  model.restoreText("local\r\n下一行\r");
  expect(model.raw()).toBe("local\r\n下一行\r");
  expect(model.dirty).toBe(true);
  expect(model.undo("left")).toBe(true);
  expect(model.raw()).toBe("disk\n");
  expect(model.dirty).toBe(false);
  expect(model.redo("left")).toBe(true);
  expect(model.raw()).toBe("local\r\n下一行\r");
});
