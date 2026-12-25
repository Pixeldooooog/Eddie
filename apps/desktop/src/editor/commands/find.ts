import { EditorSelection, type EditorState } from "@codemirror/state";
import { node } from "../../dom.js";
import { control, field, status } from "../../shell/controls.js";
import type { Editor } from "../index.js";

export function occurrences(state: EditorState, term: string, sensitive: boolean, max = 10000) {
  const matches: { from: number; to: number }[] = [];
  if (!term) return matches;
  const text = state.doc.toString();
  const pattern = new RegExp(term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), sensitive ? "gu" : "giu");
  for (const match of text.matchAll(pattern)) {
    matches.push({ from: match.index, to: match.index + match[0].length });
    if (matches.length > max) break;
  }
  return matches;
}
export function addOccurrence(state: EditorState) {
  const main = state.selection.main;
  if (main.empty) {
    const word = state.wordAt(main.head);
    return word ? EditorSelection.create([word]) : null;
  }
  const hits = occurrences(state, state.sliceDoc(main.from, main.to), true);
  const existing = state.selection.ranges;
  const available = hits.filter((hit) => !existing.some((r) => r.to > hit.from && r.from < hit.to));
  const next = available.find((hit) => hit.from >= main.to) ?? available[0];
  if (!next || existing.length >= 256) return null;
  return state.selection.addRange(EditorSelection.range(next.from, next.to), true);
}

export class Find {
  private panel = node("div", "find-in-file");
  private find = field("查找文本", "查找");
  private replace = field("替换文本", "替换为");
  private meta = node("span", "muted");
  private sensitive = false;
  private editable = node("div", "hstack");
  constructor(private editor: Editor) {
    const row = node("div", "hstack");
    const exact = control("Aa", () => {
      this.sensitive = !this.sensitive;
      exact.ariaPressed = String(this.sensitive);
      this.move(1, true);
    });
    exact.title = "区分大小写";
    row.append(
      this.find,
      exact,
      this.meta,
      control("上一个", () => this.move(-1), "back", true),
      control("下一个", () => this.move(1), "forward", true),
      control("关闭", () => this.close(), "close", true),
    );
    this.editable.append(
      this.replace,
      control("替换", () => this.change(false)),
      control("全部替换", () => this.change(true)),
    );
    this.panel.append(row, this.editable);
    this.panel.hidden = true;
    this.find.oninput = (e) => {
      if (!(e instanceof InputEvent && e.isComposing)) this.move(1, true);
    };
    this.panel.onkeydown = (e) => {
      if (e.isComposing) return;
      if (e.key === "Escape") {
        this.close();
        e.preventDefault();
      }
      if (e.key === "Enter") {
        e.preventDefault();
        if (e.target === this.replace) this.change(false);
        else this.move(e.shiftKey ? -1 : 1);
      }
    };
    editor.views.before(this.panel);
  }
  show(replace: boolean) {
    const view = this.editor.view;
    if (!view) return;
    const range = view.state.selection.main;
    if (!range.empty && range.to - range.from < 512) {
      const text = view.state.sliceDoc(range.from, range.to);
      if (!text.includes("\n")) this.find.value = text;
    }
    this.editable.hidden = !replace;
    this.panel.hidden = false;
    this.find.focus();
    this.find.select();
    this.move(1, true);
  }
  private close() {
    this.panel.hidden = true;
    this.editor.view?.focus();
  }
  private move(direction: 1 | -1, initial = false) {
    const view = this.editor.view;
    if (!view) return;
    const hits = occurrences(view.state, this.find.value, this.sensitive);
    const sel = view.state.selection.main;
    let i =
      direction === 1
        ? hits.findIndex((r) => r.from >= (initial ? sel.from : sel.to))
        : hits.findLastIndex((r) => r.to <= sel.from);
    if (i === -1) i = direction === 1 ? 0 : hits.length - 1;
    const hit = hits[i];
    this.meta.textContent = hit ? `${i + 1}/${hits.length > 10000 ? "10000+" : hits.length}` : "0";
    if (hit) view.dispatch({ selection: { anchor: hit.from, head: hit.to }, scrollIntoView: true });
  }
  private change(all: boolean) {
    const { current, view } = this.editor;
    if (!current || !view || !this.editor.writable(current)) {
      status("当前文件只读");
      return;
    }
    const hits = occurrences(view.state, this.find.value, this.sensitive);
    if (hits.length > 10000) {
      status("超过一万处匹配，请缩小查找范围");
      return;
    }
    const sel = view.state.selection.main;
    const matches = all ? hits : hits.filter((h) => h.from === sel.from && h.to === sel.to);
    if (matches.length)
      this.editor.view?.dispatch({
        changes: matches.map((h) => ({ ...h, insert: this.replace.value })),
        userEvent: "input.replace",
      });
    this.move(1);
  }
}
