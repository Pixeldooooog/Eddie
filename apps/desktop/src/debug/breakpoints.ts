import { GutterMarker, gutter } from "@codemirror/view";
import type { Breakpoint } from "../../../../contracts/tools/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { act, query } from "../shell/controls.js";

class Dot extends GutterMarker {
  constructor(readonly value: string) {
    super();
  }
  override eq(other: Dot) {
    return this.value === other.value;
  }
  override toDOM() {
    return node("span", "breakpoint-dot", this.value);
  }
}
export function toggle(items: Breakpoint[], path: string, line: number, condition?: string) {
  const match = (b: Breakpoint) => b.path === path && b.line === line;
  const rest = items.filter((p) => !match(p));
  if (condition !== undefined || rest.length === items.length)
    rest.push({ path, line, condition: condition || null });
  if (rest.length > 256) throw "file.limit";
  return rest;
}
export class Breakpoints {
  private roots = new Map<string, Breakpoint[]>();
  private busy = false;
  update: (root: Root, items: Breakpoint[]) => Promise<void> = async () => {};
  constructor(readonly editor: Editor) {
    editor.configure.add((_, tab) => {
      const { path, root } = tab.target;
      const active = new Map(
        this.list(root)
          .filter((p) => p.path === path)
          .map((p) => [p.line, p.condition]),
      );
      return gutter({
        class: "debug-gutter",
        renderEmptyElements: true,
        lineMarker: (view, block) => {
          const n = view.state.doc.lineAt(block.from).number;
          return active.has(n) ? new Dot(active.get(n) ? "◆" : "●") : null;
        },
        domEventHandlers: {
          mousedown: (view, block, event) => {
            if (!(event instanceof MouseEvent) || event.button !== 0) return false;
            const n = view.state.doc.lineAt(block.from).number;
            queueMicrotask(() => act(() => this.edit(root, path, n, event.altKey)));
            return true;
          },
        },
      });
    });
    editor.project.watch((_, prev) => {
      if (prev.generation !== editor.project.generation) this.roots.clear();
    });
    for (const condition of [false, true])
      editor.explorer.shell.add({
        id: condition ? "debug.condition" : "debug.breakpoint",
        group: "调试",
        key: condition ? "⌥F9" : "F9",
        title: condition ? "设置条件断点" : "切换当前行断点",
        run: () => {
          const { view, current } = editor;
          if (!view || !current) throw "file.missing";
          return this.edit(
            current.target.root,
            current.target.path,
            view.state.doc.lineAt(view.state.selection.main.head).number,
            condition,
          );
        },
      });
  }
  list(root: Root) {
    return this.roots.get(root.ticket.token) ?? [];
  }
  set(root: Root, next: Breakpoint[]) {
    this.roots.set(root.ticket.token, next);
    this.editor.reconfigure();
  }
  async edit(root: Root, path: string, line: number, condition: boolean) {
    if (this.busy) throw "service.busy";
    this.busy = true;
    try {
      const old = this.list(root);
      const prior = old.find((p) => p.path === path && p.line === line);
      const value = condition
        ? await query(
            "条件断点",
            prior?.condition ?? "",
            "命中时调试器会执行这个表达式。留空设为普通断点。",
            "设置",
          )
        : undefined;
      this.editor.project.check(root.ticket);
      const next = toggle(old, path, line, value);
      await this.update(root, next);
      this.editor.project.check(root.ticket);
      this.set(root, next);
    } finally {
      this.busy = false;
    }
  }
}
