import { expect, test } from "bun:test";
import { EditorState } from "@codemirror/state";
import { classify } from "../ui/keyCommit.js";

test("PF-6 ties each input to exactly one visible x or its removal", () => {
  const base = EditorState.create({ doc: "package main" });
  const insert = base.update(base.replaceSelection("x"));
  expect(classify("x", base, insert.changes, insert.state, true)).toBe("key");
  const back = insert.state.update({ changes: { from: 0, to: 1 }, selection: { anchor: 0 } });
  expect(classify("Backspace", insert.state, back.changes, back.state, true)).toBe("key");
  expect(classify("x", base, insert.changes, insert.state, false)).toBe("blur");
  const wrong = base.update(base.replaceSelection("y"));
  expect(classify("x", base, wrong.changes, wrong.state, true)).toBe("change");
  const late = base.update({ changes: { from: 0, insert: "x" }, selection: { anchor: 0 } });
  expect(classify("x", base, late.changes, late.state, true)).toBe("cursor");
  const extra = base.update({
    changes: [
      { from: 0, insert: "x" },
      { from: 2, to: 3, insert: "z" },
    ],
    selection: { anchor: 1 },
  });
  expect(classify("x", base, extra.changes, extra.state, true)).toBe("change");
});
