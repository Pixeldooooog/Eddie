import { expect, test } from "bun:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { packs } from "../../../../contracts/languages/index.js";
import samples from "../../../../tests/fixtures/languages/samples.json" with { type: "json" };
import { detect, languages } from "../../src/languages/detect.js";
import { grammar } from "../../src/languages/grammars/index.js";
import { expand } from "../../src/languages/symbols.js";

test("LS-1 exact name wins over suffix, all packs load with no SDK, manual override wins", async () => {
  expect(new Set<string>(languages)).toEqual(new Set(packs.map((p) => p.id)));
  expect(new Set(samples.map((s) => s.language))).toEqual(new Set(languages));
  for (const sample of samples) {
    const { language } = detect(sample.path, sample.text.split("\n")[0]);
    expect(sample.language).toBe(language);
    expect(detect(sample.path, "", "rust").language).toBe("rust");
    const state = EditorState.create({ doc: sample.text, extensions: await grammar(language) });
    if (language !== "plaintext") {
      const tree = ensureSyntaxTree(state, state.doc.length, 500);
      expect(tree?.length).toBe(state.doc.length);
      expect(tree?.topNode.firstChild).toBeTruthy();
    }
  }
});

test("LS-1 a single stream crosses embedded tags, expression braces, style and Markdown fences", async () => {
  for (const [name, text] of [
    [
      "vue",
      '<template>{{ 123 + fn({a: "}"}) }}</template>\n<script lang="ts">const price = 2</script>\n<style>.btn{color:red}</style>',
    ],
    ["svelte", '<b>{123 + foo({a: "}"})}</b>\n<script>const price = 2</script>'],
    ["markdown", "# Sample\n```ts\nconst price = 123\n```\n# End"],
  ] as const) {
    const state = EditorState.create({ doc: text, extensions: await grammar(name) });
    function token(s: EditorState, needle: string) {
      const tree = ensureSyntaxTree(s, s.doc.length, 500);
      return tree?.resolve(s.doc.toString().indexOf(needle) + 1).name.toLowerCase();
    }
    expect(token(state, "123")).toContain("number");
    expect(token(state, "const")).toContain("keyword");
    if (name === "vue") expect(token(state, ".btn")).toContain("property");
    const from = text.indexOf("const");
    const next = state.update({ changes: { from, to: from + 5, insert: "return" } }).state;
    expect(token(next, "return")).toContain("keyword");
    expect(token(state, "const")).toContain("keyword");
    if (name === "markdown") expect(token(next, "# End")).toContain("heading");
  }
});
test("LS-1 expand grows a word into a line and an indentation block", () => {
  let state = EditorState.create({ doc: "main {\n  word()\n}", selection: { anchor: 10 } });
  for (const selected of ["word", "  word()", "main {\n  word()"]) {
    const selection = expand(state);
    if (!selection) throw Error("expected larger selection");
    state = state.update({ selection }).state;
    expect(state.sliceDoc(selection.anchor, selection.head)).toBe(selected);
  }
});
