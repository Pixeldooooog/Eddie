import { defaultKeymap, history, redo, undo } from "@codemirror/commands";
import { EditorState, type Extension, Transaction } from "@codemirror/state";
import { EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import { measureKeys, report } from "./measure.js";

const base = [lineNumbers(), highlightActiveLine()];
function newState(doc: string, readOnly: boolean, observer: Extension) {
  return EditorState.create({
    doc,
    extensions: [
      ...base,
      observer,
      EditorState.readOnly.of(readOnly),
      history(),
      keymap.of([{ key: "Mod-z", run: undo, shift: redo }, ...defaultKeymap]),
    ],
  });
}

export class Views {
  private primary?: EditorView;
  private secondary: EditorView | undefined;
  private readonly keys;
  constructor(
    private readonly mount: HTMLElement,
    label: HTMLElement,
  ) {
    this.keys = measureKeys(label);
  }

  preload(text: string) {
    return newState(text, false, EditorView.updateListener.of(this.keys.commit));
  }

  get current() {
    return this.primary?.state;
  }

  private make(state: EditorState, measure: boolean) {
    const view = new EditorView({
      state,
      parent: this.mount,
      dispatchTransactions: (transactions, source) => {
        source.update(transactions);
        const other = source === this.primary ? this.secondary : this.primary;
        if (!other) return;
        // Only the primary holds undo history. Map the other cursor through the edits.
        for (const transaction of transactions) {
          if (!transaction.docChanged) continue;
          const event = transaction.annotation(Transaction.userEvent);
          other.update([
            other.state.update({
              changes: transaction.changes,
              ...(event ? { userEvent: event } : {}),
            }),
          ]);
        }
      },
    });
    if (measure) {
      view.contentDOM.addEventListener("keydown", this.keys.start, true);
      view.contentDOM.addEventListener("blur", this.keys.abandon);
    }
    return view;
  }

  show(content: string | EditorState, readOnly: boolean, measure: boolean) {
    this.keys.abandon();
    this.secondary?.destroy();
    this.secondary = undefined;
    this.primary?.destroy();
    const observe = EditorView.updateListener.of(this.keys.commit);
    const state =
      typeof content === "string" ? newState(content, readOnly, measure ? observe : []) : content;
    this.primary = this.make(state, measure);
    this.primary.focus();
  }

  split() {
    const main = this.primary;
    if (!main) return false;
    if (this.secondary) {
      this.secondary.destroy();
      this.secondary = undefined;
      main.focus();
    } else {
      const copy = EditorState.create({
        doc: main.state.doc,
        extensions: [
          ...base,
          EditorState.readOnly.of(main.state.readOnly),
          keymap.of([
            { key: "Mod-z", run: () => undo(main), shift: () => redo(main) },
            ...defaultKeymap,
          ]),
        ],
      });
      this.secondary = this.make(copy, false);
      this.secondary.focus();
    }
    report("split", this.secondary ? 1 : 0);
    return !!this.secondary;
  }

  edge(end: boolean) {
    const view = this.primary;
    if (!view) return;
    view.dispatch({ selection: { anchor: end ? view.state.doc.length : 0 }, scrollIntoView: true });
    view.focus();
  }

  resize() {
    this.primary?.requestMeasure();
    this.secondary?.requestMeasure();
  }
}
