import { history, invertedEffects, isolateHistory, redo, undo } from "@codemirror/commands";
import {
  type ChangeSet,
  type EditorSelection,
  EditorState,
  StateEffect,
  StateField,
  Text,
  Transaction,
} from "@codemirror/state";
import type { Format, Position } from "../../../../contracts/documents/index.js";

const endings = { lf: "\n", crLf: "\r\n", cr: "\r", mixed: "\n" } as const;
const restore = StateEffect.define<string>();
const separators: Record<string, string> = { n: "\n", r: "\r", d: "\r\n" };
function codes(text: string) {
  return (text.match(/\r\n?|\n/g) ?? [])
    .map((x) => (x === "\r\n" ? "d" : x === "\r" ? "r" : "n"))
    .join("");
}
function endingState(original: string) {
  const initial = codes(original);
  const preferred = initial[0] ?? "n";
  const field = StateField.define<string>({
    create: () => initial,
    update: (value, tr) => {
      const effect = tr.effects.find((e) => e.is(restore));
      if (effect?.is(restore)) return effect.value;
      if (!tr.docChanged) return value;
      let next = "",
        at = 0;
      tr.changes.iterChanges((start, end, _a, _b, insert) => {
        const first = tr.startState.doc.lineAt(start).number - 1;
        const last = tr.startState.doc.lineAt(end).number - 1;
        const count = insert.lines - 1;
        next +=
          value.slice(at, first) +
          value.slice(first, Math.min(first + count, last)) +
          preferred.repeat(Math.max(0, count - (last - first)));
        at = last;
      });
      return next + value.slice(at);
    },
  });
  return field;
}
export function positionAt(doc: Text, at: number): Position {
  const pos = Math.max(0, Math.min(at, doc.length));
  const line = doc.lineAt(pos);
  return { line: line.number - 1, utf16: pos - line.from };
}
export function offsetAt(doc: Text, position: Position) {
  const line = doc.line(Math.max(1, Math.min(position.line + 1, doc.lines)));
  let col = Math.min(line.length, Math.max(0, position.utf16));
  if (col > 0 && col < line.length && /[\udc00-\udfff]/.test(line.text[col] ?? "")) col--;
  return line.from + col;
}

interface Mutation {
  source: string;
  changes: ChangeSet;
  history: boolean;
  selection: EditorSelection;
}
export type Checkpoint = { doc: Text; codes: string; version: number };
export class BufferModel {
  state: EditorState;
  private lineMap: StateField<string> | undefined;
  private listeners = new Set<(event: Mutation) => void>();
  private changes = new Set<() => void>();
  private composing = new Set<string>();
  private deferred = false;
  private baseline: Checkpoint;
  version = 0;
  constructor(
    raw: string,
    private ending: Format["ending"],
    restoreEndings = false,
  ) {
    const field = restoreEndings || ending === "mixed" ? endingState(raw) : undefined;
    this.lineMap = field;
    const extensions = [history(), EditorState.allowMultipleSelections.of(true)];
    if (field)
      extensions.push(
        field,
        invertedEffects.of((tr) => (tr.docChanged ? [restore.of(tr.startState.field(field))] : [])),
      );
    this.state = EditorState.create({ doc: Text.of(raw.split(/\r\n?|\n/)), extensions });
    this.baseline = this.checkpoint();
  }
  get doc() {
    return this.state.doc;
  }
  get dirty() {
    return !this.doc.eq(this.baseline.doc) || this.eols() !== this.baseline.codes;
  }
  get isComposing() {
    return this.composing.size > 0;
  }
  private eols() {
    return this.lineMap ? this.state.field(this.lineMap) : "";
  }
  beginSave() {
    const snapshot = this.checkpoint();
    this.state = this.state.update({ annotations: isolateHistory.of("full") }).state;
    return snapshot;
  }
  checkpoint(): Checkpoint {
    if (this.isComposing) throw "service.busy";
    return { doc: this.doc, codes: this.eols(), version: this.version };
  }
  raw(snapshot = this.checkpoint()) {
    if (!this.lineMap) return snapshot.doc.sliceString(0, undefined, endings[this.ending]);
    let i = 0;
    return snapshot.doc
      .toString()
      .replaceAll("\n", () => separators[snapshot.codes[i++] ?? "n"] ?? "\n");
  }
  restoreText(text: string) {
    if (this.isComposing) throw "service.busy";
    if (!this.lineMap && (text.match(/\r\n?|\n/g) ?? []).some((s) => s !== endings[this.ending])) {
      const field = endingState(this.raw());
      this.baseline.codes = codes(this.savedText());
      this.state = this.state.update({
        effects: StateEffect.appendConfig.of([
          field,
          invertedEffects.of((tr) =>
            tr.docChanged ? [restore.of(tr.startState.field(field))] : [],
          ),
        ]),
      }).state;
      this.lineMap = field;
    }
    const tr = this.state.update({
      changes: { from: 0, to: this.doc.length, insert: Text.of(text.split(/\r\n?|\n/)) },
      effects: this.lineMap ? [restore.of(codes(text))] : [],
      annotations: isolateHistory.of("full"),
    });
    this.commit("restore", tr, false);
  }
  savedText() {
    return this.raw(this.baseline);
  }
  accept(snapshot: Checkpoint) {
    if (snapshot.version >= this.baseline.version) this.baseline = snapshot;
  }
  subscribe(fn: (event: Mutation) => void) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }
  onCommit(fn: () => void) {
    this.changes.add(fn);
    return () => this.changes.delete(fn);
  }
  composition(id: string, active: boolean) {
    if (active) this.composing.add(id);
    else {
      this.composing.delete(id);
      if (!this.isComposing && this.deferred) this.publish();
    }
  }
  private publish() {
    if (this.isComposing) {
      this.deferred = true;
      return;
    }
    this.deferred = false;
    this.version++;
    for (const listener of this.changes) listener();
  }
  apply(source: string, tr: Transaction) {
    if (!tr.docChanged) return;
    if (!this.doc.eq(tr.startState.doc)) throw "command.stale";
    if (!this.state.selection.eq(tr.startState.selection)) {
      this.state = this.state.update({
        selection: tr.startState.selection,
        annotations: Transaction.addToHistory.of(false),
      }).state;
    }
    const event = tr.annotation(Transaction.userEvent);
    const update = this.state.update({
      changes: tr.changes,
      selection: tr.newSelection,
      ...(event ? { userEvent: event } : { annotations: isolateHistory.of("full") }),
    });
    this.commit(source, update, false);
  }
  private commit(source: string, tr: Transaction, fromHistory: boolean) {
    this.state = tr.state;
    for (const listener of this.listeners)
      listener({ source, changes: tr.changes, history: fromHistory, selection: tr.newSelection });
    this.publish();
  }
  undo(source: string) {
    return (
      !this.isComposing &&
      undo({ state: this.state, dispatch: (tr) => this.commit(source, tr, true) })
    );
  }
  redo(source: string) {
    return (
      !this.isComposing &&
      redo({ state: this.state, dispatch: (tr) => this.commit(source, tr, true) })
    );
  }
}
export class OpenGate {
  private active = new Map<string, symbol>();
  begin(group: string) {
    const token = Symbol(group);
    this.active.set(group, token);
    return { group, token };
  }
  isCurrent(request: { group: string; token: symbol }) {
    return this.active.get(request.group) === request.token;
  }
  reset() {
    this.active.clear();
  }
}
