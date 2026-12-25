import type { EditorSelection, Text } from "@codemirror/state";
import type {
  Document as Data,
  Format,
  Revision,
  Snapshot,
  Span,
} from "../../../../contracts/documents/index.js";
import { keyOf, type Target } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { report } from "../shell/controls.js";
import { BufferModel, positionAt } from "./model.js";

export class DocumentTab {
  language: import("../languages/detect.js").Language = "plaintext";
  languageSource = "默认";
  readonly model: BufferModel;
  disk: Revision;
  format: Format;
  readonly lease: string | null;
  readonly owner: string | null;
  conflict = false;
  unprotected = false;
  lastDirty = false;
  saving = false;
  private marked = false;
  private marks = Promise.resolve();
  constructor(
    readonly target: Target,
    source: Data,
    restoreEndings = false,
  ) {
    this.disk = source.disk;
    this.format = source.format;
    this.lease = source.lease;
    this.owner = source.owner;
    this.model = new BufferModel(source.text, this.format.ending, restoreEndings);
  }
  get key() {
    return keyOf(this.target);
  }
  get name() {
    return this.target.path.split("/").at(-1) ?? this.target.path;
  }
  get location() {
    return { ticket: this.target.root.ticket, path: this.target.path };
  }
  get dirty() {
    return this.model.dirty;
  }
  belongs(target: Target) {
    const { root, path } = this.target;
    return (
      root.ticket.token === target.root.ticket.token &&
      (path === target.path || path.startsWith(`${target.path}/`))
    );
  }
  mark(force = false) {
    if (!this.lease || (!force && this.marked === this.dirty)) return;
    const dirty = this.dirty;
    this.marked = dirty;
    const args = {
      ticket: this.location.ticket,
      lease: this.lease,
      version: this.model.version,
      dirty,
    };
    this.marks = this.marks.then(async () => {
      try {
        await request("mark", args, ok);
      } catch (err) {
        this.marked = !dirty;
        report(err);
      }
    });
  }
  async syncVersion() {
    this.mark(true);
    await this.marks;
  }
  async release() {
    if (!this.lease) return;
    await this.marks;
    await release(this.target, this.lease);
  }
  snapshot(selection: EditorSelection): Snapshot {
    const { doc, version } = this.model.checkpoint();
    const ranges = selection.ranges.map((r) => span(doc, r.from, r.to));
    return {
      location: this.location,
      disk: this.disk,
      documentVersion: version,
      contentId: `${this.disk.id}-${this.disk.digest}-${version}`,
      ranges,
      dirty: this.dirty,
    };
  }
}
const ok = (v: unknown): v is true => v === true;
export function release(target: Target, lease: string) {
  return request("release", { ticket: target.root.ticket, lease }, ok);
}
export function span(doc: Text, start: number, end: number): Span {
  return { start: positionAt(doc, start), end: positionAt(doc, end) };
}
