import { element, node } from "../dom.js";
import { request } from "../ipc.js";
import type { Preferences } from "../settings/index.js";
import { commands } from "../settings/protocol.js";
import { act, control, status } from "../shell/controls.js";
import type { Icon } from "../shell/icons.js";
import type { Shell } from "../shell/index.js";
import { type Project, recent } from "../workspace.js";
import { fromAction, type Option, picker } from "./palette.js";

export class Commands {
  constructor(
    private shell: Shell,
    private project: Project,
    private prefs: Preferences,
  ) {}
  async init() {
    const { project, prefs, shell } = this;
    const catalog = await request("commands", undefined, commands);
    const handlers: Record<string, () => unknown> = {
      "workspace.open": () => project.change("choose", { append: false }),
      "workspace.add": () => project.change("choose", { append: true }),
      "workspace.close": () => project.change("close"),
      "workspace.recent": async () => {
        const records = await this.history();
        if (!records.length) {
          status("还没有最近项目");
          return;
        }
        picker("打开最近项目", records);
      },
      "workspace.trust": () => project.trust(),
      "commands.open": () => this.open(),
      "settings.open": () => prefs.open(),
    };
    for (const command of catalog) {
      const handler = Object.hasOwn(handlers, command.id) ? handlers[command.id] : null;
      if (!handler) throw "command.unknown";
      shell.add({
        ...command,
        run: handler,
        enabled: () =>
          !["workspace.trust", "workspace.close"].includes(command.id) ||
          project.state.roots.length > 0,
      });
    }
    const menus = element("menus");
    for (const group of ["文件", "视图"]) {
      menus.append(
        control(
          group,
          () => this.open(group),
          undefined,
          false,
          group === "视图" ? "secondary" : "",
        ),
      );
    }
    const launcher = control(
      "查找命令和设置",
      () => shell.run("commands.open"),
      "search",
      false,
      "launcher",
    );
    launcher.append(node("kbd", "push", "⇧⌘P"));
    element("launcher").append(launcher);
    element("layout-tools").append(
      control("设置 · ⌘,", () => shell.run("settings.open"), "settings", true),
    );
    for (const [id, symbol] of [
      ["workspace.open", "folder"],
      ["commands.open", "command"],
      ["settings.open", "settings"],
    ] as [string, Icon][]) {
      const a = shell.shortcuts.all.get(id);
      if (!a) continue;
      const b = control(a.title, () => shell.run(id), symbol);
      if (a.key) b.append(node("kbd", "", a.key));
      element("start-actions").append(b);
    }
    project.watch(() => this.update());
    await this.update();
  }
  open(group?: string, query = "") {
    const items: Option[] = [];
    for (const entry of this.shell.shortcuts.all.values()) {
      if ((group && group !== entry.group) || entry.enabled?.() === false) continue;
      const option = fromAction(entry, (id) => this.shell.run(id));
      if (this.shell.shortcuts.conflicts.has(entry.key ?? "")) option.hint = "快捷键冲突";
      items.push(option);
    }
    if (!group) {
      for (const item of this.prefs.data?.items ?? [])
        items.push({
          title: item.title,
          hint: "设置",
          keywords: `${item.key} ${item.aliases}`,
          choose: () => this.prefs.open(item.key),
        });
    }
    picker(group ?? "命令与设置", items, query, "搜索名称、设置键或快捷键");
  }
  async history(): Promise<Option[]> {
    return (await recent()).map((item) => ({
      title: item.names.join(" · "),
      choose: () => this.project.change("reopen", { id: item.id }),
    }));
  }
  async update() {
    const root = this.project.root;
    document.title = root ? `${root.name} — Eddie` : "Eddie";
    const info = element("project-info");
    info.replaceChildren();
    if (root) {
      const options = this.project.state.roots;
      const name = control(
        root.name,
        () =>
          picker(
            "切换当前根目录",
            options.map((r, i) => ({
              title: r.name,
              hint: `${i + 1} · ${r.singleFile ? "文件" : "目录"}`,
              choose: () => this.project.select(r),
            })),
          ),
        root.singleFile ? "file" : "folder",
      );
      info.append(
        name,
        control(
          root.trusted ? "已信任" : "只读 · 信任…",
          () => this.project.trust(root),
          "shield",
          false,
          root.trusted ? "" : "trust",
        ),
      );
    } else {
      info.append(control("打开项目", () => this.shell.run("workspace.open"), "folder"));
    }
    const list = element("recents");
    list.replaceChildren();
    if (root) return;
    const entries = await this.history();
    if (this.project.root || !entries.length) return;
    list.append(node("h3", "", "最近打开"));
    for (const entry of entries.slice(0, 6)) {
      list.append(control(entry.title, () => act(entry.choose), "history"));
    }
  }
}
