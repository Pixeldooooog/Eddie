import type { ChangeSet, EditorState } from "@codemirror/state";

export function classify(
  key: "x" | "Backspace",
  before: EditorState,
  changes: ChangeSet,
  after: EditorState,
  focused: boolean,
) {
  if (!focused) return "blur";
  const { head, empty } = before.selection.main;
  if (!empty || before.selection.ranges.length !== 1) return "selection";
  let edits = 0;
  let matched = false;
  changes.iterChanges((from, to, _start, _end, insert) => {
    edits++;
    matched =
      key === "x"
        ? from === head && to === head && insert.length === 1 && insert.sliceString(0, 1) === "x"
        : from === head - 1 &&
          to === head &&
          !insert.length &&
          before.doc.sliceString(from, to) === "x";
  });
  if (edits !== 1 || !matched) return "change";
  if (!after.selection.main.empty || after.selection.main.head !== head + (key === "x" ? 1 : -1))
    return "cursor";
  return "key";
}
