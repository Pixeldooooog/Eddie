import type { EditorState } from "@codemirror/state";
import type { Suggestion } from "../../../../contracts/languages/index.js";
import { offsetAt, positionAt } from "../editor/model.js";

export function replacement(state: EditorState, item: Suggestion) {
  const main = state.selection.main;
  if (state.selection.ranges.length !== 1 || !main.empty) throw "command.invalid";
  const cursor = main.head;
  if (item.span) {
    const from = offsetAt(state.doc, item.span.start),
      to = offsetAt(state.doc, item.span.end);
    const exact = (n: number, p: typeof item.span.start) => {
      const current = positionAt(state.doc, n);
      return p.line === current.line && p.utf16 === current.utf16;
    };
    if (!exact(from, item.span.start) || !exact(to, item.span.end) || from > cursor || to < cursor)
      throw "command.stale";
    return { from, to, insert: item.text };
  }
  const word = state.wordAt(cursor);
  const prefix = word ? state.sliceDoc(word.from, cursor) : "";
  const from =
    word && item.text.toLowerCase().startsWith(prefix.toLowerCase()) ? word.from : cursor;
  return { from, to: cursor, insert: item.text };
}
