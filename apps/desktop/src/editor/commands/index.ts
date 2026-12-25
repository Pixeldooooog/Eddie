import { addCursorAbove, addCursorBelow, indentWithTab, toggleComment } from "@codemirror/commands";
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  foldService,
  indentOnInput,
  indentService,
  indentUnit,
} from "@codemirror/language";
import { EditorState, type Extension } from "@codemirror/state";
import { crosshairCursor, EditorView, keymap, rectangularSelection } from "@codemirror/view";
import { picker } from "../../commands/palette.js";
import { detect, type Language, labels } from "../../languages/detect.js";
import { grammar } from "../../languages/grammars/index.js";
import { query, report, status } from "../../shell/controls.js";
import type { DocumentTab } from "../document.js";
import type { Editor } from "../index.js";
import { addOccurrence, Find } from "./find.js";

function indentation(text: string, tab: number) {
  let n = 0;
  for (const c of text) {
    if (c === " ") n++;
    else if (c === "\t") n += tab - (n % tab);
    else break;
  }
  return n;
}
export function fold(state: EditorState, from: number, to: number) {
  const line = state.doc.lineAt(from);
  const base = indentation(line.text, state.tabSize);
  if (!line.text.trim() || line.number >= state.doc.lines) return null;
  let last = to;
  for (let i = line.number + 1; i <= Math.min(line.number + 2048, state.doc.lines); i++) {
    const next = state.doc.line(i);
    if (!next.text.trim()) continue;
    if (indentation(next.text, state.tabSize) <= base) break;
    last = next.to;
  }
  return last > to ? { from: to, to: last } : null;
}
const indent = indentService.of((context, pos) => {
  const { state } = context;
  const current = state.doc.lineAt(pos);
  if (current.number < 2) return 0;
  const before = state.doc.line(current.number - 1).text.trimEnd();
  const start = indentation(before, state.tabSize);
  const extra = /[{:([,]$/.test(before) && !before.endsWith(",");
  const close = /^\s*[}\])]/.test(current.text);
  return Math.max(0, start + (Number(extra) - Number(close)) * context.unit);
});

export function commands(editor: Editor) {
  const { shell } = editor.explorer;
  const find = new Find(editor);
  const make = (id: string, title: string, key: string, run: () => unknown) =>
    shell.add({
      id,
      title,
      key,
      run,
      group: "编辑",
      enabled: () => !!editor.current && ["editor", "left"].includes(shell.focusRegion),
    });
  make("editor.find", "在文件中查找", "⌘F", () => find.show(false));
  make("editor.replace", "在文件中替换", "⌥⌘R", () => find.show(true));
  make("editor.line", "跳转到行", "⌃G", async () => {
    const tab = editor.current;
    if (!tab) return;
    const value = await query("跳转到行或行列", "", "例如 42 或 42:16", "跳转");
    const parts = value.match(/^([1-9]\d{0,8})(?::([1-9]\d{0,7}))?$/);
    if (!parts) throw "command.invalid";
    await editor.open({
      ...tab.target,
      line: Number(parts[1]) - 1,
      column: Number(parts[2] ?? 1) - 1,
      focus: true,
    });
  });
  make("editor.comment", "切换行注释", "⌘/", () => editor.view && toggleComment(editor.view));
  make("editor.occurrence", "选择下一个相同文本", "⌘D", () => {
    const view = editor.view;
    if (!view) return;
    const selection = addOccurrence(view.state);
    if (selection) view.dispatch({ selection, scrollIntoView: true });
  });
  make(
    "editor.cursorUp",
    "向上添加光标",
    "⌥⌘ArrowUp",
    () => editor.view && addCursorAbove(editor.view),
  );
  make(
    "editor.cursorDown",
    "向下添加光标",
    "⌥⌘ArrowDown",
    () => editor.view && addCursorBelow(editor.view),
  );
  const loaded = new WeakMap<DocumentTab, Extension>();
  const load = async (tab: DocumentTab, override?: Language) => {
    const selected = detect(tab.target.path, tab.model.doc.line(1).text, override);
    const changed = tab.language !== selected.language;
    tab.language = selected.language;
    if (changed) for (const fn of editor.onLanguage) fn(tab);
    tab.languageSource = selected.source;
    try {
      const syntax = await grammar(selected.language);
      if (tab.language !== selected.language || editor.docs.get(tab.key) !== tab) return;
      loaded.set(tab, syntax);
      editor.reconfigure();
      editor.render();
    } catch (error) {
      report(error);
      status("语法加载失败，保留文本编辑");
    }
  };
  editor.onOpen.add((tab) => {
    if (tab.disk.size <= 4 * 1024 * 1024) load(tab).catch(report);
  });
  editor.chooseLanguage = (tab) =>
    picker("选择语言", [
      { title: "按文件自动检测", choose: () => load(tab) },
      ...(Object.keys(labels) as Language[]).map((id) => ({
        title: labels[id],
        keywords: id,
        choose: () => load(tab, id),
      })),
    ]);
  make(
    "editor.language",
    "选择语言模式",
    "",
    () => editor.current && editor.chooseLanguage?.(editor.current),
  );
  editor.configure.add((_, tab) => {
    const width = Number(editor.prefs.value("editor.tabSize") ?? 2);
    return [
      loaded.get(tab) ?? [],
      bracketMatching(),
      foldService.of(fold),
      foldGutter(),
      indent,
      indentOnInput(),
      EditorState.tabSize.of(width),
      indentUnit.of(" ".repeat(width)),
      keymap.of([indentWithTab, ...foldKeymap]),
      rectangularSelection(),
      crosshairCursor(),
      editor.prefs.value("editor.wrap") === true ? EditorView.lineWrapping : [],
    ];
  });
}
