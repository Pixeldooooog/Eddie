import { expect, test } from "bun:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { addOccurrence, occurrences } from "../../src/editor/commands/find.js";
import { fold } from "../../src/editor/commands/index.js";
import { detect } from "../../src/languages/detect.js";
import { grammar } from "../../src/languages/grammars/index.js";

test("R4 find is literal, multiselection uses UTF-16, fold keeps closing brace", () => {
  const state = EditorState.create({
    doc: "func a. {\n  a. 🐕\n}\n",
    selection: { anchor: 5, head: 7 },
    extensions: [EditorState.allowMultipleSelections.of(true)],
  });
  expect(occurrences(state, "a.", true)).toHaveLength(2);
  expect(occurrences(state, "[a]*", false)).toHaveLength(0);
  expect(addOccurrence(state)?.ranges.length).toBe(2);
  expect(fold(state, 0, state.doc.line(1).to)?.to).toBe(state.doc.line(2).to);
});
test("R7 detect via filename, suffix, shebang and manual override, then load a real stream grammar", async () => {
  expect(detect("Dockerfile.test").language).toBe("dockerfile");
  expect(detect("lib/x.tsx").language).toBe("typescriptreact");
  expect(detect("start", "#!/usr/bin/env python3").language).toBe("python");
  expect(detect("x.py", "", "go").source).toBe("手动");
  for (const [name, sample] of [
    ["go", "func main() { /* test */ }"],
    ["markdown", "# Header\n**bold**"],
    ["html", '<a class="x">中文</a>'],
  ] as const) {
    const state = EditorState.create({ doc: sample, extensions: await grammar(name) });
    const tree = ensureSyntaxTree(state, state.doc.length, 500);
    expect(tree?.length).toBe(sample.length);
    expect(tree?.topNode.firstChild).toBeTruthy();
  }
});
