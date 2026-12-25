import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView } from "@codemirror/view";
import {
  type Diagnostic,
  type Diagnostics,
  diagnostics,
} from "../../../../contracts/languages/index.js";
import { node } from "../dom.js";
import type { DocumentTab } from "../editor/document.js";
import { offsetAt } from "../editor/model.js";
import { jump } from "../languages/symbols.js";
import { control, report } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { lsp, type Services } from "./session.js";

const update = StateEffect.define<DecorationSet>();
const marks = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update: (value, tr) => {
    if (tr.docChanged) return Decoration.none;
    for (const effect of tr.effects) if (effect.is(update)) return effect.value;
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});
export class Problems {
  readonly page: HTMLElement;
  private results = new Map<DocumentTab, Diagnostics>();
  private timers = new Map<DocumentTab, number>();
  private label = node("span", "muted truncate");
  private rows = node("div", "problems-list");
  action: ((tab: DocumentTab, d: Diagnostic) => HTMLElement) | undefined;
  constructor(
    readonly services: Services,
    readonly bottom: Sections,
  ) {
    const { editor } = services;
    this.page = bottom.add("diagnostics", "问题", () => this.render());
    const refresh = control("检查当前文件", () => {
      if (editor.current) return this.check(editor.current, true);
    });
    refresh.dataset.focus = "";
    const header = node("div", "hstack problems-toolbar");
    header.append(refresh, this.label);
    this.page.append(header, this.rows);
    editor.configure.add(() => marks);
    services.invalidate.add((tab) => {
      this.cancel(tab);
      if (this.results.delete(tab)) {
        this.draw(tab, []);
        this.render();
      }
    });
    services.updated.add((tab) => this.schedule(tab, 0));
    editor.project.watch(() => this.render());
    editor.onRender.add((tab) => {
      const data = this.results.get(tab);
      if (data && data.version === tab.model.version) this.draw(tab, data.items ?? []);
      this.render();
    });
  }
  private cancel(tab: DocumentTab) {
    clearTimeout(this.timers.get(tab));
    this.timers.delete(tab);
  }
  private schedule(tab: DocumentTab, attempt: number) {
    this.cancel(tab);
    if (attempt >= 5 || !this.services.get(tab)) return;
    const delay = [380, 750, 1400, 2500, 4000][attempt] ?? 4000;
    this.timers.set(
      tab,
      window.setTimeout(() => {
        this.timers.delete(tab);
        if (!this.services.get(tab)) return;
        this.check(tab, attempt === 0, attempt + 1).catch((e) => {
          if (e !== "command.stale" && e !== "command.cancelled") report(e);
        });
      }, delay),
    );
  }
  async check(tab: DocumentTab, pull: boolean, attempt = 0) {
    this.cancel(tab);
    const data = await this.services.use(tab, "diagnostics", async (link, version) => {
      const path = tab.target.path;
      const result = await lsp(
        link.ticket,
        { action: "diagnostics", lease: link.lease, path, version, pull },
        diagnostics,
      );
      if (
        result.version !== version ||
        result.generation !== link.lease.generation ||
        result.items?.some((d) => d.target.path !== path)
      )
        throw "command.stale";
      return result;
    });
    if (
      this.services.get(tab)?.lease.generation !== data.generation ||
      tab.model.version !== data.version
    )
      return;
    this.results.set(tab, data);
    this.draw(tab, data.items ?? []);
    this.render();
    if (!data.items && !data.unversioned) this.schedule(tab, attempt);
  }
  current(tab: DocumentTab, item: Diagnostic) {
    const data = this.results.get(tab);
    return (
      !!data &&
      data.generation === this.services.get(tab)?.lease.generation &&
      data.version === tab.model.version &&
      tab.model.version === item.documentVersion &&
      data.items?.includes(item) === true &&
      !tab.model.isComposing
    );
  }
  show(tab: DocumentTab) {
    this.bottom.select("diagnostics");
    return this.check(tab, true);
  }
  private draw(tab: DocumentTab, items: Diagnostic[]) {
    for (const pane of this.services.editor.panes) {
      const view = pane.view;
      if (!view || pane.current !== tab || !view.state.field(marks, false)) continue;
      const ranges = items.flatMap((d) => {
        const doc = view.state.doc;
        const from = offsetAt(doc, d.target.start),
          to = offsetAt(doc, d.target.end);
        if (from >= to) return [];
        return [
          Decoration.mark({
            class: `diagnostic d${d.severity}`,
            attributes: { title: d.message },
          }).range(from, to),
        ];
      });
      view.dispatch({ effects: update.of(Decoration.set(ranges, true)) });
    }
  }
  render() {
    const { editor } = this.services;
    this.rows.replaceChildren();
    let count = 0,
      waiting = 0,
      unversioned = 0,
      received = 0;
    for (const [tab, data] of this.results) {
      if (
        tab.location.ticket.token !== editor.project.root?.ticket.token ||
        tab.model.version !== data.version
      )
        continue;
      if (data.items === null) {
        if (data.unversioned) unversioned++;
        else waiting++;
        continue;
      }
      received++;
      for (const item of data.items) {
        count++;
        if (count > 512) continue;
        const row = node("div", `hstack problem d${item.severity}`);
        const { target } = item;
        const button = control(item.message, () => {
          if (this.results.get(tab) !== data || tab.model.version !== item.documentVersion)
            throw "command.stale";
          return jump(editor, tab.target.root, target);
        });
        button.prepend(node("span", "level", ["", "错误", "警告", "信息", "提示"][item.severity]));
        button.append(
          node(
            "span",
            "muted truncate push",
            `${target.path}:${target.start.line + 1}:${target.start.utf16 + 1}`,
          ),
        );
        row.append(button);
        if (this.action) row.append(this.action(tab, item));
        this.rows.append(row);
      }
    }
    const stats = [`${received} 个已返回文件 · ${count} 条诊断`];
    if (waiting) stats.push(`${waiting} 个文件尚无版本诊断`);
    if (unversioned) stats.push(`${unversioned} 个文件的推送缺少版本，已忽略`);
    if (count > 512) stats.push("仅显示前 512 项");
    this.label.textContent = stats.join(" · ");
    this.label.title = this.label.textContent;
    if (!count)
      this.rows.append(
        node(
          "p",
          "hint",
          received ? "已收到的结果中没有问题。" : "尚无可显示的结果。只接收当前版本的诊断。",
        ),
      );
  }
}
