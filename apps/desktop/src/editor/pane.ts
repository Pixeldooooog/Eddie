import { defaultKeymap } from "@codemirror/commands";
import {
  Compartment,
  EditorSelection,
  EditorState,
  type Extension,
  Transaction,
} from "@codemirror/state";
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { node } from "../dom.js";
import type { Open } from "../explorer/branches.js";
import type { DocumentTab } from "./document.js";
import { offsetAt, positionAt } from "./model.js";

interface Position {
  state: EditorState;
  top: number;
  left: number;
}
export interface PaneEvents {
  focus: (pane: Pane) => void;
  selected: (pane: Pane) => void;
  allowed: (tab: DocumentTab) => boolean;
  configure: (pane: Pane, tab: DocumentTab) => Extension;
}
export class Pane {
  readonly dom = node("div", "editor-pane");
  readonly tabs: DocumentTab[] = [];
  current: DocumentTab | undefined;
  preview: DocumentTab | undefined;
  view: EditorView | undefined;
  private memory = new Map<DocumentTab, Position>();
  private feeds = new Map<DocumentTab, () => void>();
  private config = new Compartment();
  constructor(
    readonly id: string,
    private events: PaneEvents,
  ) {
    this.dom.dataset.pane = id;
    this.dom.addEventListener("focusin", () => events.focus(this));
    this.dom.onpointerdown = () => events.focus(this);
  }
  private extensions(tab: DocumentTab) {
    const allowed = this.events.allowed(tab);
    return [
      EditorState.readOnly.of(!allowed),
      EditorView.contentAttributes.of({
        "aria-label": tab.target.path,
        "aria-readonly": String(!allowed),
        autocorrect: "off",
        spellcheck: "false",
      }),
      this.events.configure(this, tab),
    ];
  }
  private initial(tab: DocumentTab) {
    return EditorState.create({
      doc: tab.model.doc,
      extensions: [
        this.config.of(this.extensions(tab)),
        EditorState.allowMultipleSelections.of(true),
        lineNumbers(),
        drawSelection(),
        highlightActiveLine(),
        highlightActiveLineGutter(),
        highlightSpecialChars(),
        keymap.of([
          { key: "Mod-z", run: () => this.events.allowed(tab) && tab.model.undo(this.id) },
          { key: "Mod-Shift-z", run: () => this.events.allowed(tab) && tab.model.redo(this.id) },
          ...defaultKeymap,
        ]),
        EditorView.updateListener.of((update) => {
          if (update.selectionSet || update.docChanged) this.events.selected(this);
        }),
        EditorView.domEventHandlers({
          compositionstart: () => {
            tab.model.composition(this.id, true);
          },
          compositionend: () => {
            queueMicrotask(() => tab.model.composition(this.id, false));
          },
          beforeinput: (e) => {
            if (e.inputType === "historyUndo" || e.inputType === "historyRedo") {
              e.preventDefault();
              if (this.events.allowed(tab)) {
                if (e.inputType === "historyUndo") tab.model.undo(this.id);
                else tab.model.redo(this.id);
              }
              return true;
            }
            return false;
          },
        }),
      ],
    });
  }
  private listen(tab: DocumentTab) {
    const dispose = tab.model.subscribe((event) => {
      if (event.source === this.id && !event.history) return;
      const view = this.current === tab ? this.view : undefined;
      const saved = this.memory.get(tab);
      const state = view?.state ?? saved?.state;
      if (!state) return;
      const tx = state.update({
        changes: event.changes,
        ...(event.source === this.id ? { selection: event.selection, scrollIntoView: true } : {}),
        annotations: Transaction.addToHistory.of(false),
      });
      if (view) view.update([tx]);
      else if (saved) saved.state = tx.state;
    });
    this.feeds.set(tab, dispose);
  }
  private detach() {
    if (this.view && this.current) {
      this.memory.set(this.current, {
        state: this.view.state,
        top: this.view.scrollDOM.scrollTop,
        left: this.view.scrollDOM.scrollLeft,
      });
      this.view.destroy();
    }
    this.current = undefined;
    this.view = undefined;
  }
  activate(tab: DocumentTab, options: Open) {
    if (this.current !== tab) {
      this.detach();
      this.current = tab;
      if (!this.tabs.includes(tab)) {
        this.tabs.push(tab);
        this.listen(tab);
      }
      const old = this.memory.get(tab);
      this.memory.delete(tab);
      const state = old
        ? old.state.update({ effects: this.config.reconfigure(this.extensions(tab)) }).state
        : this.initial(tab);
      const view = new EditorView({
        parent: this.dom,
        state,
        dispatchTransactions: (txs, source) => {
          if (txs.some((t) => t.docChanged) && !this.events.allowed(tab)) return;
          source.update(txs);
          for (const tx of txs) if (tx.docChanged) tab.model.apply(this.id, tx);
        },
      });
      this.view = view;
      view.contentDOM.dataset.focus = "";
      if (old) {
        view.scrollDOM.scrollTop = old.top;
        view.scrollDOM.scrollLeft = old.left;
        if (options.line === undefined)
          view.requestMeasure({
            read: () => old,
            write: (pos, v) => {
              if (this.view === v) {
                v.scrollDOM.scrollTop = pos.top;
                v.scrollDOM.scrollLeft = pos.left;
              }
            },
          });
      }
    }
    if (options.line !== undefined && this.view) {
      const view = this.view;
      const at = (utf16: number) => offsetAt(view.state.doc, { line: options.line ?? 0, utf16 });
      const selection = EditorSelection.single(
        at(options.column ?? 0),
        at(options.end ?? options.column ?? 0),
      );
      view.dispatch({
        selection,
        effects: EditorView.scrollIntoView(selection.main, { y: "center" }),
      });
    }
    if (options.focus) this.view?.focus();
  }
  reconfigure() {
    if (this.view && this.current)
      this.view.dispatch({ effects: this.config.reconfigure(this.extensions(this.current)) });
  }
  address(): Open | undefined {
    if (!this.current || !this.view) return;
    const { doc, selection } = this.view.state;
    const pos = positionAt(doc, selection.main.head);
    return {
      ...this.current.target,
      line: pos.line,
      column: pos.utf16,
      pin: this.current !== this.preview,
      focus: true,
    };
  }
  remove(tab: DocumentTab) {
    const at = this.tabs.indexOf(tab);
    if (at < 0) return;
    if (this.preview === tab) this.preview = undefined;
    this.tabs.splice(at, 1);
    if (this.current === tab) this.detach();
    this.memory.delete(tab);
    this.feeds.get(tab)?.();
    this.feeds.delete(tab);
    const next = this.tabs[Math.min(at, this.tabs.length - 1)];
    if (!this.current && next) this.activate(next, next.target);
  }
  dispose() {
    this.detach();
    for (const dispose of this.feeds.values()) dispose();
    this.feeds.clear();
    this.memory.clear();
    this.tabs.length = 0;
    this.dom.remove();
  }
}
