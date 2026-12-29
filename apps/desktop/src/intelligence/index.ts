import { hoverTooltip } from "@codemirror/view";
import { string } from "../../../../contracts/files/index.js";
import {
  answer,
  type Capability,
  capabilities,
  type Location,
  type Suggestion,
} from "../../../../contracts/languages/index.js";
import { type Option, picker } from "../commands/palette.js";
import { element, node } from "../dom.js";
import type { DocumentTab } from "../editor/document.js";
import type { Editor } from "../editor/index.js";
import { positionAt } from "../editor/model.js";
import { keyOf } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { jump } from "../languages/symbols.js";
import { ask, control, status } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { replacement } from "./complete.js";
import { Problems } from "./diagnostics.js";
import { lsp, Services } from "./session.js";

const keys: Partial<Record<Capability, string>> = {
  definition: "F12",
  references: "⇧F12",
  implementation: "⌘F12",
  typeDefinition: "⌥F12",
  hover: "⌘K",
  completion: "⌥Escape",
  diagnostics: "⇧⌘M",
};
const tools: Capability[] = [
  "definition",
  "typeDefinition",
  "references",
  "implementation",
  "hover",
  "completion",
  "callHierarchy",
  "documentSymbol",
  "diagnostics",
];
export class Intelligence {
  readonly services: Services;
  readonly problems: Problems;
  readonly extra = new Map<Capability, () => unknown>();
  constructor(
    readonly editor: Editor,
    bottom: Sections,
  ) {
    const { shell } = editor.explorer;
    this.services = new Services(editor);
    this.problems = new Problems(this.services, bottom);
    shell.add({
      id: "language.tools",
      group: "语言",
      title: "语言工具与服务",
      keywords: "LSP SDK",
      enabled: () => !!editor.current,
      run: () => this.menu(),
    });
    for (const capability of tools) {
      shell.add({
        id: `language.${capability}`,
        group: "语言",
        title: capability === "callHierarchy" ? "查看谁调用了这里" : capabilities[capability],
        keywords: `LSP ${capability}`,
        key: keys[capability] ?? "",
        enabled: () => !!editor.current,
        run: () => this.run(capability),
      });
    }
    shell.add({
      id: "language.outgoing",
      group: "语言",
      title: "查看这里调用了谁",
      enabled: () => !!editor.current,
      run: () => this.run("callHierarchy", true),
    });
    editor.onRender.add((tab) => {
      const link = this.services.get(tab);
      const button = control(link ? `● ${link.lease.server}` : "语言工具", () => this.menu());
      if (link) button.classList.add("language-ready");
      element("breadcrumbs").append(button);
    });
    editor.configure.add((_, tab) =>
      hoverTooltip(
        async (view, pos) => {
          const link = this.services.get(tab);
          if (
            !link?.lease.capabilities.includes("hover") ||
            this.services.busy(tab) ||
            editor.view !== view ||
            tab.model.isComposing ||
            link.version !== tab.model.version
          )
            return null;
          const word = view.state.wordAt(pos);
          if (!word) return null;
          try {
            const data = await this.navigate(tab, "hover", pos, false);
            if (!data.hover || editor.view !== view || tab.model.version !== data.version)
              return null;
            return {
              pos: word.from,
              end: word.to,
              above: true,
              create: () => ({ dom: node("pre", "language-hover", data.hover) }),
            };
          } catch {
            return null;
          }
        },
        { hoverTime: 540, hideOnChange: true },
      ),
    );
    editor.views.addEventListener("click", (event) => {
      if (!event.metaKey || event.altKey || event.shiftKey || event.button !== 0) return;
      const view = editor.view;
      if (!view || !(event.target instanceof Element) || !view.contentDOM.contains(event.target))
        return;
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
      if (pos === null || !view.state.wordAt(pos)) return;
      view.dispatch({ selection: { anchor: pos } });
      shell.run("language.definition");
    });
  }
  async menu() {
    const tab = this.editor.current;
    if (!tab) return;
    const data = await this.services.discover(tab);
    if (this.editor.current !== tab) throw "command.stale";
    const link = this.services.get(tab);
    const options: Option[] = [
      {
        title: `${tab.language} · ${tab.languageSource}`,
        hint: "切换语言",
        choose: () => this.editor.chooseLanguage?.(tab),
      },
      {
        title: "查看安装情况、连接与最近失败",
        hint: data.server
          ? `${data.server.name} · ${data.server.installed ? "已找到" : "未找到"}`
          : "无服务配置",
        choose: () => ask("语言工具", this.services.inspect(tab, data), []),
      },
    ];
    if (!link && data.server?.installed)
      options.push({
        title: "连接并检查当前文件",
        hint: data.server.name,
        choose: async () => {
          await this.services.connect(tab, data);
          return this.problems.show(tab);
        },
      });
    if (link || data.server?.installed) {
      for (const key of [...tools, ...this.extra.keys()]) {
        if (link && !link.lease.capabilities.includes(key)) continue;
        options.push({
          title: capabilities[key],
          hint: link ? link.lease.server : "首次使用需连接",
          key: keys[key] ?? "",
          choose: () => this.editor.explorer.shell.run(`language.${key}`),
        });
        if (key === "callHierarchy")
          options.push({ title: "查看出站调用", choose: () => this.run(key, true) });
      }
    }
    if (link)
      options.push({
        title: `停止 ${link.lease.server}`,
        hint: link.lease.encoding,
        choose: () => this.services.stop(link),
      });
    picker("语言工具", options);
  }
  private navigate(tab: DocumentTab, capability: Capability, cursor: number, outgoing: boolean) {
    const position = positionAt(tab.model.doc, cursor);
    return this.services.use(tab, capability, async (link, version) => {
      const query = { path: tab.target.path, version, position, capability, outgoing };
      const data = await lsp(link.ticket, { action: "navigate", lease: link.lease, query }, answer);
      if (data.generation !== link.lease.generation || data.version !== version)
        throw "command.stale";
      return data;
    });
  }
  private async open(tab: DocumentTab, location: Location) {
    const { editor } = this;
    const root = tab.target.root;
    const { target, version, stamp } = location;
    editor.project.check(root.ticket);
    const doc = editor.docs.get(keyOf({ root, path: target.path }));
    if (version !== null) {
      if (!doc || doc.model.version !== version || doc.disk.stamp !== stamp) throw "command.stale";
    } else {
      if (doc?.dirty || doc?.model.isComposing) throw "file.changed";
      const current = await request(
        "stamp",
        { location: { ticket: root.ticket, path: target.path } },
        string,
      );
      if (current !== stamp || (doc && doc.disk.stamp !== stamp)) throw "file.changed";
    }
    return jump(editor, root, target);
  }
  private complete(tab: DocumentTab, item: Suggestion) {
    const { editor } = this;
    const view = editor.view;
    if (!editor.writable(tab) || !view || tab !== editor.current || tab.model.isComposing)
      throw "command.denied";
    const changes = replacement(view.state, item);
    view.dispatch({
      changes,
      selection: { anchor: changes.from + changes.insert.length },
      scrollIntoView: true,
      userEvent: "input.complete",
    });
    view.focus();
  }
  async run(capability: Capability, outgoing = false) {
    const { editor } = this;
    const tab = editor.current,
      view = editor.view;
    if (!tab || !view) return;
    if (capability === "diagnostics") return this.problems.show(tab);
    const cursor = view.state.selection.main.head;
    const first = !this.services.get(tab);
    const data = await this.navigate(tab, capability, cursor, outgoing);
    const verify = () => {
      if (
        editor.current !== tab ||
        editor.view !== view ||
        view.state.selection.main.head !== cursor ||
        tab.model.version !== data.version ||
        this.services.get(tab)?.lease.generation !== data.generation
      )
        throw "command.stale";
    };
    verify();
    if (first)
      this.problems.check(tab, false).catch(() => status("未取到当前版本的诊断，可手动检查"));
    const label =
      capability === "callHierarchy"
        ? outgoing
          ? "出站调用"
          : "入站调用"
        : capabilities[capability];
    const note = data.skipped ? ` · 跳过 ${data.skipped} 项或超出范围` : "";
    if (capability === "hover") {
      if (!data.hover) {
        status("此处暂无说明");
        return;
      }
      await ask("悬浮说明", data.hover, []);
      return;
    }
    if (data.choices.length) {
      picker(
        label + note,
        data.choices.map((item) => ({
          title: item.label,
          hint: item.detail,
          choose: () => {
            verify();
            this.complete(tab, item);
          },
        })),
      );
      return;
    }
    const [only] = data.locations;
    if (
      only &&
      data.locations.length === 1 &&
      ["definition", "typeDefinition", "implementation"].includes(capability)
    ) {
      if (note) status(note);
      return this.open(tab, only);
    }
    if (!data.locations.length) {
      status(`${label} · 无可用结果${note}`);
      return;
    }
    picker(
      label + note,
      data.locations.map((loc) => ({
        title: loc.target.label || loc.target.path,
        hint: `${loc.target.path}:${loc.target.start.line + 1}:${loc.target.start.utf16 + 1}`,
        choose: () => {
          verify();
          return this.open(tab, loc);
        },
      })),
    );
  }
}
