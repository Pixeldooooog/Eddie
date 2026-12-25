import { defaultKeymap } from "@codemirror/commands";
import { EditorState, Text } from "@codemirror/state";
import {
  Decoration,
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { type Change, lineDiff } from "./diff.js";
import { button, element, fileIcon, node } from "./dom.js";
import { capture, handler, position } from "./sample.js";

// Only color a few tokens in the fixed sample. No language service or project code.
function tokens(doc: Text) {
  const match =
    /\/\/[^\n]*|"(?:[^"\\\n]|\\.)*"|\b(?:func|type|package|const|interface|export|return|if|nil)\b|\b\d+\b|\b\w+(?=\()/g;
  const marks = [];
  for (const token of doc.toString().matchAll(match)) {
    const word = token[0];
    const className = word.startsWith("//")
      ? "comment"
      : word.startsWith('"')
        ? "string"
        : /^\d/.test(word)
          ? "number"
          : token.input[token.index + word.length] === "("
            ? "function"
            : "keyword";
    marks.push(
      Decoration.mark({ class: `tok-${className}` }).range(token.index, token.index + word.length),
    );
  }
  return EditorView.decorations.of(Decoration.set(marks));
}

function header(path: string, review: boolean) {
  const name = path.split("/").at(-1) ?? path;
  element("file").textContent = name;
  element("path").textContent = `› ${path.replaceAll("/", " › ")}`;
  const badge = fileIcon(name);
  element("language").className = badge.className;
  element("language").textContent = badge.textContent;
  element("diff").hidden = !review;
  element("editor").hidden = review;
  element("actions").hidden = review;
  button("back").hidden = !review;
  button("selectExample").hidden = true;
}

function renderChange(change: Change) {
  const rows = lineDiff(change.before ?? "", change.after ?? "");
  const body = node("div", "patch");
  const label = node("div", "diffLabel", change.label);
  let first: HTMLElement | undefined;
  let added = 0,
    removed = 0;
  for (const row of rows) {
    const line = node("div", "diffLine");
    if (row.sign !== " ") {
      first ??= line;
      if (row.sign === "+") {
        line.classList.add("add");
        added++;
      } else {
        line.classList.add("remove");
        removed++;
      }
    }
    const source = node("code", "", row.raw.replace(/\r?\n$/, ""));
    if (row.raw.endsWith("\r\n")) source.append(node("small", "", " CRLF"));
    if (!row.raw.endsWith("\n")) source.append(node("small", "", " 无末尾换行"));
    line.append(
      node("span", "", String(row.old ?? "")),
      node("span", "", String(row.next ?? "")),
      node("b", "", row.sign),
      source,
    );
    body.append(line);
  }
  label.append(node("span", "plus", `+${added}`), node("span", "minus", `−${removed}`));
  const container = element("diff");
  container.replaceChildren(label, body);
  if (!rows.length) body.append(node("p", "empty", "空文件"));
  container.scrollTop = 0;
  container.scrollLeft = 0;
  first?.scrollIntoView({ block: "center", inline: "nearest" });
  container.focus({ preventScroll: true });
  element("position").textContent = "只读差异";
}

type Saved = { state: EditorState; source: string; top: number; left: number };

export class Reader {
  private readonly view = new EditorView({ parent: element("editor") });
  private readonly saved = new Map<string, Saved>();
  path = "";
  source = "";
  review: Change | undefined;

  constructor(private readonly changed: () => void) {
    button("selectExample").onclick = () => {
      const doc = this.view.state.doc;
      if (this.review || this.path !== handler || doc.lines < 62) return;
      this.select(doc.line(42).from, doc.line(62).from);
    };
  }

  get selection() {
    return this.review ? null : capture(this.path, this.view.state);
  }

  private display() {
    if (this.review) return;
    const state = this.view.state;
    const head = state.selection.main.head;
    const row = state.doc.lineAt(head);
    const text = this.selection?.reference ?? "拖选代码，加入助手输入框";
    element("selection").textContent = text;
    element("selection").title = text;
    element("position").textContent = `行 ${row.number}，列 ${head - row.from + 1}    UTF-8`;
    this.changed();
  }

  private create(path: string, source: string) {
    const doc = Text.of(source.split(/\r\n?|\n/));
    return EditorState.create({
      doc,
      extensions: [
        lineNumbers(),
        highlightActiveLine(),
        highlightActiveLineGutter(),
        drawSelection(),
        EditorState.readOnly.of(true),
        EditorView.editable.of(false),
        EditorView.contentAttributes.of({
          tabindex: "0",
          "aria-label": path,
          "aria-readonly": "true",
        }),
        keymap.of(defaultKeymap),
        tokens(doc),
        EditorView.updateListener.of((update) => {
          if (update.selectionSet) this.display();
        }),
      ],
    });
  }

  private select(anchor: number, head = anchor) {
    const middle = Math.floor((anchor + head) / 2);
    this.view.dispatch({
      selection: { anchor, head },
      effects: EditorView.scrollIntoView(middle, { y: "center" }),
    });
    this.view.focus();
  }

  open(path: string, source: string, at?: { line: number; column: number }) {
    const { view } = this;
    if (this.path)
      this.saved.set(this.path, {
        source: this.source,
        state: view.state,
        top: view.scrollDOM.scrollTop,
        left: view.scrollDOM.scrollLeft,
      });
    const prior = this.saved.get(path);
    const cached = prior?.source === source ? prior : undefined;
    const state = cached?.state ?? this.create(path, source);
    const anchor = at ? position(state.doc, at.line, at.column) : undefined;
    if (anchor === null) return false;
    this.path = path;
    this.source = source;
    this.review = undefined;
    header(path, false);
    button("selectExample").hidden = path !== handler || state.doc.lines < 62;
    if (state !== view.state) view.setState(state);
    view.requestMeasure();
    if (anchor !== undefined) this.select(anchor);
    else if (cached) {
      view.scrollDOM.scrollTop = cached.top;
      view.scrollDOM.scrollLeft = cached.left;
    }
    this.display();
    return true;
  }

  show(change: Change, available: boolean) {
    this.review = change;
    header(change.path, true);
    button("back").disabled = !available;
    renderChange(change);
    this.changed();
  }

  dispose() {
    this.view.destroy();
  }
}
