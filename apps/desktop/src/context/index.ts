import type { Payload } from "../../../../contracts/panels/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import type { Editor } from "../editor/index.js";
import type { FileActions } from "../explorer/actions.js";
import { keyOf, type Row } from "../explorer/branches.js";
import { act, ask, status } from "../shell/controls.js";
import { deliver, type Endpoint } from "./delivery.js";
import { options, rangeOf, reference } from "./rules.js";

export class Context {
  target: () => Endpoint | undefined = () => undefined;
  focus: () => void;
  private drag: Row[] = [];
  constructor(
    private editor: Editor,
    actions: FileActions,
  ) {
    const { explorer } = editor;
    const { shell } = explorer;
    this.focus = () => shell.focus("assistant");
    const add = (id: string, title: string, run: () => unknown, key?: string) =>
      shell.add({ id, title, run, group: "助手", ...(key ? { key } : {}) });
    add("assistant.insert", "加入当前助手输入框", () => this.current(), "⌘L");
    add("assistant.selectionText", "插入所选代码正文", () => this.selection(true), "⌥⌘L");
    add("assistant.return", "回到助手面板", () => this.focus(), "⇧⌘L");
    add("assistant.file", "插入当前文件路径", () => this.selection(false, true));
    actions.extra.add((row) =>
      this.usable(row)
        ? [
            {
              title: "加入助手输入框",
              hint: this.target()?.label ?? "选择助手",
              key: "⌘L",
              choose: () => this.nodes(this.items(row)),
            },
          ]
        : [],
    );
    const previous = explorer.decorate;
    explorer.decorate = (row, item) => {
      previous(row, item);
      if (!this.usable(row)) return;
      item.draggable = true;
      item.ondragstart = (event) => {
        if (!event.dataTransfer) return;
        this.drag = this.items(row);
        event.dataTransfer.setData("application/x-eddie-nodes", "local");
        event.dataTransfer.effectAllowed = "copy";
      };
      item.ondragend = () => {
        this.drag = [];
      };
    };
    editor.views.addEventListener("contextmenu", (e) => {
      const doc = editor.current;
      const view = editor.view;
      if (
        !doc ||
        !view ||
        !(e.target instanceof Node) ||
        !view.dom.contains(e.target) ||
        doc.model.isComposing
      )
        return;
      e.preventDefault();
      const selected = view.state.selection.ranges.some((r) => !r.empty);
      picker(doc.name, [
        ...(selected
          ? [
              {
                title: "插入选区引用",
                key: "⌘L",
                hint: this.target()?.label ?? "选择助手",
                choose: () => this.selection(),
              },
              { title: "插入选中正文", key: "⌥⌘L", choose: () => this.selection(true) },
              {
                title: "复制选区",
                key: "⌘C",
                choose: () =>
                  navigator.clipboard.writeText(
                    view.state.selection.ranges
                      .map((r) => view.state.sliceDoc(r.from, r.to))
                      .join("\n"),
                  ),
              },
            ]
          : []),
        { title: "插入文件路径", choose: () => this.selection(false, true) },
        { title: "在目录中显示", key: "⇧⌘E", choose: () => explorer.locate(doc.target) },
        { title: "与磁盘比较", choose: () => editor.showConflict?.(doc) },
      ]);
    });
  }
  private usable(row: Row) {
    return !row.more && ["file", "directory"].includes(row.entry.kind);
  }
  private items(row: Row) {
    const selected = this.editor.explorer.selected;
    return selected.some((item) => item.key === row.key) ? selected : [row];
  }
  drop(area: HTMLElement, target: () => Endpoint | undefined) {
    area.ondragover = (e) => {
      if (!this.drag.length || !e.dataTransfer?.types.includes("application/x-eddie-nodes")) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "copy";
      area.classList.add("drop-zone");
    };
    area.ondragleave = () => area.classList.remove("drop-zone");
    area.ondrop = (e) => {
      e.preventDefault();
      e.stopPropagation();
      area.classList.remove("drop-zone");
      if (!e.isTrusted || e.dataTransfer?.getData("application/x-eddie-nodes") !== "local") return;
      const rows = this.drag;
      this.drag = [];
      const endpoint = target();
      if (!endpoint) return;
      endpoint.focus();
      act(() => this.nodes(rows, endpoint));
    };
  }
  private require(root: Root) {
    const dest = this.target();
    if (!dest) {
      this.focus();
      status("请先启动目标助手。原选区仍保留。");
      return;
    }
    if (root.ticket.token !== dest.panel.ticket.token) {
      status(`目标 ${dest.label} 属于其他项目，请先切换助手`);
      return;
    }
    return dest;
  }
  async send(root: Root, body: Payload, verify = () => true) {
    const to = this.require(root);
    if (to) await deliver(to, body, () => verify() && !!this.editor.project.rootFor(root.ticket));
  }
  async nodes(items: Row[], target?: Endpoint) {
    const first = items[0];
    if (
      !first ||
      !items.every((row) => this.usable(row) && row.root.ticket.token === first.root.ticket.token)
    )
      throw "file.invalidPath";
    const to = target ?? this.require(first.root);
    if (!to) return;
    if (to.panel.ticket.token !== first.root.ticket.token) throw "workspace.expired";
    const refs = items.map((row) => reference(row.path, row.entry.kind === "directory"));
    for (const item of items) {
      const doc = this.editor.docs.get(keyOf(item));
      if (doc?.dirty) {
        if ((await ask("文件有未保存的修改", item.path, ["保存后插入路径"])) !== 0) return;
        if (!to.selected() || !(await this.editor.save?.(doc)) || doc.dirty) return;
      }
    }
    await deliver(to, { source: "tree", references: refs, text: null }, () =>
      items.every(
        (row) =>
          !!this.editor.project.rootFor(row.root.ticket) &&
          !this.editor.docs.get(keyOf(row))?.dirty,
      ),
    );
  }
  async selection(asText = false, file = false) {
    const { current: doc, view } = this.editor;
    if (!doc || !view) return this.focus();
    if (doc.model.isComposing) throw "service.busy";
    const selection = view.state.selection;
    if (!file && selection.ranges.every((r) => r.empty)) return this.focus();
    const to = this.require(doc.target.root);
    if (!to) return;
    const snap = doc.snapshot(selection);
    const spans = snap.ranges.filter((_, i) => !selection.ranges[i]?.empty);
    const verify = () =>
      this.editor.current === doc &&
      doc.model.version === snap.documentVersion &&
      !doc.model.isComposing &&
      !!this.editor.view?.state.selection.eq(selection);
    if (!asText && doc.dirty) {
      const canSave = this.editor.writable(doc) && !doc.conflict;
      if (file && !canSave) throw "file.changed";
      const choices = file ? ["保存后插入路径"] : options(doc.dirty, canSave);
      const choice = await ask(`${to.label} · 文件尚未保存`, doc.target.path, choices);
      if (choice < 0) return;
      if (!verify() || !to.selected()) throw "command.stale";
      asText = choices[choice] === "插入选中正文";
      if (!asText && (!(await this.editor.save?.(doc)) || doc.dirty)) return;
    }
    const base = reference(doc.target.path, false);
    if (!asText) base.disk = doc.disk;
    const references =
      file || asText ? [base] : spans.map((range) => ({ ...base, ...rangeOf(range) }));
    const text = asText
      ? selection.ranges
          .filter((r) => !r.empty)
          .map((r) => view.state.sliceDoc(r.from, r.to))
          .join("\n")
      : null;
    await deliver(to, { source: file ? "file" : "selection", references, text }, verify);
  }
  private current() {
    const { explorer } = this.editor;
    if (explorer.tree.contains(document.activeElement)) {
      const rows = explorer.selected;
      return rows.length ? this.nodes(rows) : this.focus();
    }
    if (explorer.shell.focusRegion === "assistant") return this.focus();
    return this.selection();
  }
}
