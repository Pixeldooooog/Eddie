import { node } from "../dom.js";
import { request } from "../ipc.js";
import { ask, control, dialog, field, report, status } from "../shell/controls.js";
import { theme } from "../shell/index.js";
import type { Project } from "../workspace.js";
import { LayoutPreview } from "./preview.js";
import {
  format,
  labels,
  type Page,
  page,
  preview,
  receipt,
  type Scope,
  type Setting,
  type Value,
} from "./protocol.js";

export class Preferences {
  data: Page | undefined;
  private dock = new LayoutPreview(() => {
    for (const fn of this.listeners) fn();
  });
  get position() {
    return this.dock.position(this.value("terminal.position"));
  }
  private sequence = 0;
  private undoToken: string | null = null;
  private listeners = new Set<() => void>();
  constructor(private project: Project) {
    project.watch(() => {
      this.dock.reset();
      this.undoToken = null;
      return this.refresh();
    });
  }
  watch(fn: () => void) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }
  value(key: string) {
    return this.data?.items.find((x) => x.key === key)?.effective.value;
  }
  private call<T>(body: object, valid: (v: unknown) => v is T) {
    const context = {
      ticket: this.project.root?.ticket ?? null,
      generation: this.project.generation,
    };
    return request("settings", { context, request: body }, valid);
  }
  async refresh() {
    const sequence = ++this.sequence;
    try {
      const result = await this.call({ action: "inspect" }, page);
      if (sequence !== this.sequence) return;
      this.data = result;
      const mode = this.value("window.theme");
      theme(mode === "dark" || mode === "light" ? mode : "system");
      const style = document.documentElement.style;
      style.setProperty("--font-size", `${this.value("editor.fontSize")}px`);
      style.setProperty("--mono", `"${this.value("editor.fontFamily")}",Menlo,monospace`);
      style.setProperty("--terminal-font", `${this.value("terminal.fontSize")}px`);
      style.setProperty("--line-height", String(Number(this.value("editor.lineHeight")) / 100));
      for (const update of this.listeners) update();
    } catch (e) {
      if (sequence !== this.sequence) return;
      status("无法读取设置，保留上次有效值。请检查设置文件。");
      throw e;
    }
  }
  async change(key: string, scope: Scope, value: Value | null) {
    const proposal = await this.call({ action: "preview", key, scope, value }, preview);
    const before = proposal.before,
      after = proposal.after;
    const info = [
      `${this.project.root?.name ?? "Eddie"} · ${labels[scope]} · ${proposal.file}`,
      key,
      proposal.restart ? "需要重启" : "无需重启",
      `预览有效期 ${proposal.seconds} 秒`,
      key === "editor.formatOnSave" ? "影响此范围内所有已连接且支持格式化的语言。" : "",
      `将写入   ${format(proposal.previous)} → ${format(proposal.next)}`,
      `生效值   ${format(before.value)}（${labels[before.scope]}） → ${format(after.value)}（${labels[after.scope]}）`,
      after.scope !== scope && value !== null ? "更高优先级配置将继续覆盖此项。" : "",
      scope === "local" ? "请确认 Git 已忽略项目私有配置。" : "",
    ].filter(Boolean);
    if ((await ask("确认修改设置", info.join("\n"), ["应用设置"])) !== 0) return false;
    const result = await this.call({ action: "apply", token: proposal.token }, receipt);
    if (key === "terminal.position") this.dock.reset();
    this.undoToken = result.undo;
    await this.refresh();
    status(
      `已读回 · ${result.result.title} ${format(result.result.effective.value)}（${labels[result.result.effective.scope]}）`,
    );
    return true;
  }
  async undo() {
    if (!this.undoToken) return;
    const result = await this.call({ action: "undo", token: this.undoToken }, receipt).catch(
      async (error) => {
        if (error === "command.stale") {
          this.undoToken = null;
          await this.refresh();
          await ask("无法撤销", "同一设置已变化或撤销已过期。已保留现值，请重新预览。", []);
        }
        throw error;
      },
    );
    this.undoToken = null;
    await this.refresh();
    status(`已撤销 · ${result.result.title}`);
  }
  async layout(position: "right" | "bottom") {
    await this.dock.preview(position, this.value("terminal.position"));
  }
  async open(key?: string, query = "") {
    await this.refresh();
    const data = this.data;
    if (!data) throw "command.invalid";
    const { box, content } = dialog("设置", "settings");
    const search = field("查找设置", "按名称或设置键查找", query);
    const toolbar = node("div", "hstack");
    const undo = control(
      "撤销上次设置",
      async () => {
        await this.undo();
        draw();
      },
      "back",
    );
    const list = node("div", "settings-list");
    const feedback = node("div", "muted");
    feedback.role = "status";
    toolbar.append(search, undo);
    if (this.dock.available)
      toolbar.append(
        control("撤销布局", () => {
          this.dock.undo();
          box.close();
        }),
      );
    content.append(toolbar, feedback, list);
    const draw = () => {
      const filter = search.value.toLowerCase().trim();
      list.replaceChildren();
      undo.disabled = !this.undoToken;
      for (const item of this.data?.items ?? []) {
        if (!matches(item, filter)) continue;
        list.append(
          this.row(item, data.project, async (scope, value) => {
            try {
              if (!(await this.change(item.key, scope, value))) return;
              const current = this.data?.items.find((s) => s.key === item.key)?.effective;
              if (current)
                feedback.textContent = `已读回 ${item.key} · ${format(current.value)} · ${labels[current.scope]}`;
              draw();
              focus(item.key);
            } catch (err) {
              feedback.textContent = "设置未写入，请核对配置后重新预览";
              report(err);
            }
          }),
        );
      }
      if (!list.childElementCount) list.append(node("p", "hint", "未找到匹配设置"));
    };
    const focus = (target: string) => {
      const input = list.querySelector<HTMLElement>(`[data-setting="${CSS.escape(target)}"]`);
      input?.scrollIntoView({ block: "center" });
      input?.focus();
      return !!input && document.activeElement === input;
    };
    search.oninput = draw;
    draw();
    box.showModal();
    if (!key) {
      search.focus();
      return true;
    }
    const ok = focus(key);
    if (ok) {
      const item = data.items.find((s) => s.key === key);
      if (item)
        feedback.textContent =
          item.title +
          " · 生效值 " +
          format(item.effective.value) +
          " · " +
          labels[item.effective.scope] +
          (key === "editor.tabSize" ? "。外部格式化器和 EditorConfig 的影响未知。" : "");
    }
    if (!ok) feedback.textContent = "未能定位设置，请重新搜索。";
    return ok;
  }
  private row(
    item: Setting,
    project: boolean,
    apply: (scope: Scope, value: Value | null) => Promise<void>,
  ) {
    const row = node("div", "setting");
    const key = node("div", "setting-name");
    key.append(node("strong", "", item.title), node("code", "", item.key));
    const scope = node("select", "scope");
    scope.setAttribute("aria-label", "设置范围");
    for (const layer of item.scopes) {
      if (layer !== "user" && !project) continue;
      scope.append(new Option(labels[layer], layer));
    }
    const input = inputFor(item);
    input.dataset.setting = item.key;
    input.setAttribute("aria-label", item.title);
    const layers = node(
      "p",
      "setting-layers",
      item.layers.map((s) => `${labels[s.scope]} ${format(s.value)}`).join("   →   "),
    );
    const reset = control("继承", () => apply(scope.value as Scope, null));
    const commit = control("预览", () =>
      apply(
        scope.value as Scope,
        item.kind === "number"
          ? Number(input.value)
          : item.kind === "toggle"
            ? input.value === "true"
            : input.value,
      ),
    );
    const sync = () => {
      const layer = item.layers.find((s) => s.scope === scope.value);
      reset.disabled = !layer;
      input.value = String(layer?.value ?? item.effective.value);
    };
    scope.onchange = sync;
    sync();
    const edit = node("div", "hstack");
    edit.append(scope, input, reset, commit);
    row.append(key, edit, layers);
    return row;
  }
}
export function matches(item: Pick<Setting, "title" | "key" | "aliases">, filter: string) {
  return filter
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .every((t) => `${item.title} ${item.key} ${item.aliases}`.toLowerCase().includes(t));
}
function inputFor(item: Setting) {
  if (item.kind === "number") {
    const input = field(item.title);
    input.type = "number";
    input.min = String(item.min);
    input.max = String(item.max);
    return input;
  }
  const input = node("select", "");
  for (const choice of item.kind === "toggle" ? [true, false] : item.choices)
    input.append(new Option(format(choice), String(choice)));
  return input;
}
