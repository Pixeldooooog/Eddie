import type { EditorState } from "@codemirror/state";
import { number } from "../../../../contracts/files/index.js";
import { type Anchor, anchor } from "../../../../contracts/languages/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { element } from "../dom.js";
import { fold } from "../editor/commands/index.js";
import type { DocumentTab } from "../editor/document.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { control, query, status } from "../shell/controls.js";

interface Outline {
  rows: Anchor[];
  truncated: boolean;
  skipped: number;
}
function outline(v: unknown): v is Outline {
  return (
    object(v) &&
    number(v.skipped) &&
    typeof v.truncated === "boolean" &&
    Array.isArray(v.rows) &&
    v.rows.length <= 512 &&
    v.rows.every(anchor)
  );
}
export function jump(editor: Editor, root: Root, row: Anchor) {
  editor.project.check(root.ticket);
  return editor.open({
    root,
    path: row.path,
    line: row.start.line,
    column: row.start.utf16,
    end: row.start.line === row.end.line ? row.end.utf16 : row.start.utf16,
    focus: true,
    origin: "symbol",
  });
}
export function expand(state: EditorState) {
  const { from, to } = state.selection.main;
  const word = state.wordAt(from);
  if (word && word.to >= to && (word.from < from || word.to > to))
    return { anchor: word.from, head: word.to };
  const line = state.doc.lineAt(from);
  if (to <= line.to && (line.from < from || to < line.to))
    return { anchor: line.from, head: line.to };
  for (let i = line.number; i > Math.max(0, line.number - 256); i--) {
    const row = state.doc.line(i);
    const block = fold(state, row.from, row.to);
    if (block && block.to >= to && (row.from < from || block.to > to))
      return { anchor: row.from, head: block.to };
  }
  return undefined;
}
export function symbols(editor: Editor) {
  const { shell } = editor.explorer;
  const cache = new WeakMap<DocumentTab, { version: number; language: string; data: Outline }>();
  const cached = (tab: DocumentTab) => {
    const item = cache.get(tab);
    if (item?.version === tab.model.version && item.language === tab.language) return item.data;
    return undefined;
  };
  const crumb = control("文件大纲", () => show(false));
  crumb.title = "文件大纲 · ⌘T";
  const refresh = (tab: DocumentTab) => {
    if (tab !== editor.current) return;
    const line = editor.active.address()?.line ?? 0;
    const closest = cached(tab)?.rows.findLast((row) => row.start.line <= line);
    const text = closest ? `≈ ${closest.label}` : "文件大纲";
    if (crumb.firstChild && crumb.firstChild.textContent !== text)
      crumb.firstChild.textContent = text;
  };
  editor.onRender.add((tab) => {
    if (tab.language === "plaintext") return;
    element("breadcrumbs").append(crumb);
    refresh(tab);
  });
  editor.onSelection.add(refresh);
  const show = async (project: boolean) => {
    const tab = editor.current;
    const root = project ? editor.project.root : tab?.target.root;
    if (!root || (!tab && !project)) return;
    const term = project
      ? await query("在当前根查找符号", "", "输入声明名称的一部分，留空查看首批结果。", "查找")
      : "";
    const docs = project
      ? [...editor.docs.values()].filter(
          (t) =>
            t.target.root.ticket.token === root.ticket.token &&
            (t.dirty || t.languageSource === "手动" || t === tab),
        )
      : tab
        ? [tab]
        : [];
    if (docs.some((d) => d.model.isComposing)) throw "service.busy";
    if (
      docs.length > 128 ||
      docs.reduce((size, d) => size + d.model.doc.length, 0) > 16 * 1024 * 1024
    )
      throw "file.limit";
    const snapshots = docs.map((doc) => ({
      doc,
      version: doc.model.version,
      language: doc.language,
    }));
    const check = () => {
      editor.project.check(root.ticket);
      if (
        (!project && tab !== editor.current) ||
        snapshots.some(
          ({ doc, version, language }) =>
            editor.docs.get(doc.key) !== doc ||
            doc.model.version !== version ||
            doc.language !== language,
        )
      )
        throw "command.stale";
    };
    check();
    let data = !project && tab ? cached(tab) : undefined;
    if (!data) {
      const buffers = docs.map((t) => ({
        path: t.target.path,
        language: t.language,
        text: t.model.doc.toString(),
      }));
      status("正在读取本地符号…");
      try {
        data = await request(
          "symbols",
          { ticket: root.ticket, query: { project, term, buffers } },
          outline,
        );
      } finally {
        status("");
      }
      check();
      if (!project && tab) {
        cache.set(tab, { version: tab.model.version, language: tab.language, data });
        refresh(tab);
      }
    }
    const title = project ? "项目符号" : "文件大纲";
    const flags = [
      data.truncated ? "结果已截断" : "",
      data.skipped ? `跳过 ${data.skipped} 项` : "",
    ].filter(Boolean);
    const summary = [title, "近似声明", ...flags].join(" · ");
    if (!data.rows.length) {
      status(`${summary} · 无匹配`);
      return;
    }
    picker(
      summary,
      data.rows.map((row) => ({
        title: row.label,
        hint: `${project ? `${row.path} · ` : ""}第 ${row.start.line + 1} 行`,
        choose: () => {
          check();
          return jump(editor, root, row);
        },
      })),
    );
  };
  shell.add({
    id: "symbols.file",
    title: "文件大纲",
    group: "导航",
    keywords: "outline symbol",
    key: "⌘T",
    enabled: () => !!editor.current,
    run: () => show(false),
  });
  shell.add({
    id: "symbols.project",
    title: "查找项目符号",
    group: "导航",
    keywords: "workspace symbol",
    key: "⌥⌘T",
    enabled: () => !!editor.project.root,
    run: () => show(true),
  });
  shell.add({
    id: "symbols.expand",
    title: "扩展选择到单词、行或缩进块",
    group: "编辑",
    key: "⌃⇧ArrowRight",
    enabled: () => !!editor.view,
    run: () => {
      const view = editor.view;
      if (!view) return;
      const selection = expand(view.state);
      if (selection) view.dispatch({ selection, scrollIntoView: true });
      view.focus();
    },
  });
}
