import { type Option, picker } from "../commands/palette.js";
import { request } from "../ipc.js";
import { ask, control, query, status } from "../shell/controls.js";
import { parentPath, type Row, type Target } from "./branches.js";
import type { Explorer } from "./index.js";

type Operation =
  | { action: "create"; directory: boolean; path: string }
  | ({ path: string; id: string; directory: boolean } & (
      | { action: "move"; to: string }
      | { action: "trash" }
    ));

function join(dir: string, leaf: string) {
  return dir ? `${dir}/${leaf}` : leaf;
}
export class FileActions {
  readonly extra = new Set<(row: Row) => Option[]>();
  before: (row: Row) => boolean = () => true;
  after: (old: Target, moved?: Target) => unknown = () => {};
  constructor(private view: Explorer) {
    view.context = (row) => this.menu(row);
    const focused = () => view.focused;
    const active = () => view.tree.contains(document.activeElement) && !!focused();
    for (const [id, title, key] of [
      ["file.actions", "目录操作", "⇧F10"],
      ["file.rename", "重命名", "F2"],
      ["file.trash", "移到废纸篓", "⌘Backspace"],
      ["file.copyPath", "复制相对路径", "⌥⌘C"],
    ] as const) {
      view.shell.add({
        id,
        title,
        key,
        group: "文件",
        scope: "left",
        enabled: active,
        run: () => {
          const item = focused();
          if (!item) return;
          if (id === "file.actions") return this.menu(item);
          if (id === "file.copyPath") return this.copy(item);
          return this.transfer(item, id === "file.rename" ? "rename" : "trash");
        },
      });
    }
    view.shell.add({
      id: "file.new",
      title: "新建文件",
      key: "⌘N",
      group: "文件",
      run: () => this.create(focused(), false),
    });
    view.toolbar.append(
      control(
        "新建文件或目录",
        () => {
          const item = focused();
          picker("新建", this.creation(item));
        },
        "add",
        true,
      ),
    );
  }
  private creation(row?: Row) {
    return [
      { title: "新建文件", choose: () => this.create(row, false) },
      { title: "新建文件夹", choose: () => this.create(row, true) },
    ];
  }
  private async copy(row: Row) {
    const text = row.path || ".";
    try {
      await navigator.clipboard.writeText(text);
      status("已复制相对路径");
    } catch {
      await query("请按 ⌘C 复制相对路径", text, "剪贴板不可用。", "完成");
    }
  }
  menu(row: Row) {
    if (row.more) return;
    const choices: Option[] = [];
    if (row.entry.kind === "file")
      choices.push({
        title: "打开并固定",
        choose: () => this.view.open({ root: row.root, path: row.path, pin: true, focus: true }),
      });
    if (!row.root.singleFile) choices.push(...this.creation(row));
    choices.push({ title: "复制相对路径", key: "⌥⌘C", choose: () => this.copy(row) });
    for (const add of this.extra) choices.push(...add(row));
    if (!row.root.singleFile && row.path && ["file", "directory"].includes(row.entry.kind)) {
      choices.push(
        { title: "重命名", key: "F2", choose: () => this.transfer(row, "rename") },
        { title: "移动到…", choose: () => this.transfer(row, "move") },
        { title: "移到废纸篓", key: "⌘⌫", choose: () => this.transfer(row, "trash") },
      );
    }
    picker(row.path || row.root.name, choices);
  }
  private async execute(target: Target, operation: Operation) {
    const { root } = target;
    if (root.singleFile) throw "command.denied";
    const current = this.view.project.rootFor(root.ticket);
    if (!current) throw "workspace.expired";
    if (!current.trusted && !(await this.view.project.trust(current))) throw "command.cancelled";
    try {
      await request(
        "fileOperation",
        { ticket: root.ticket, operation },
        (v): v is true => v === true,
      );
    } catch (error) {
      if (error === "service.unavailable" && operation.action === "trash") {
        status("此位置无法安全移入废纸篓，未永久删除");
        return false;
      }
      throw error;
    }
    this.view.project.check(root.ticket);
    await this.view.directory(root, operation.path);
    return true;
  }
  private async create(row: Row | undefined, directory: boolean) {
    const root = row?.root ?? this.view.project.root;
    if (!root) {
      this.view.shell.run("workspace.open");
      return;
    }
    const dir = row ? (row.entry.kind === "directory" ? row.path : parentPath(row.path)) : "";
    const leaf = await query(
      directory ? "新建文件夹" : "新建文件",
      "",
      `${root.name}/${dir}`,
      "创建",
    );
    if (!leaf || leaf.includes("/")) throw "file.invalidPath";
    const path = join(dir, leaf);
    const target = { root, path };
    if (!(await this.execute(target, { action: "create", path, directory }))) return;
    if (!directory) await this.view.open({ ...target, pin: true, focus: true });
    else await this.view.locate(target);
  }
  private async transfer(row: Row, kind: "rename" | "move" | "trash") {
    if (
      !row.path ||
      row.root.singleFile ||
      row.more ||
      !["directory", "file"].includes(row.entry.kind)
    )
      throw "command.denied";
    const fields = { path: row.path, id: row.entry.id, directory: row.entry.kind === "directory" };
    if (!this.before(row)) {
      status("请先处理该位置的未保存文件");
      return;
    }
    if (kind === "trash") {
      if (
        (await ask(
          "移到废纸篓？",
          `${row.root.name}/${row.path}${fields.directory ? "\n包括此目录的所有内容。" : ""}`,
          ["移到废纸篓"],
        )) === 0 &&
        (await this.execute(row, { ...fields, action: "trash" }))
      )
        await this.after(row);
      return;
    }
    const name =
      kind === "rename"
        ? await query("重命名", row.entry.name)
        : await query("移动到", row.path, `相对于 ${row.root.name}，包含新文件名`, "移动");
    if (!name || (kind === "rename" && name.includes("/"))) throw "file.invalidPath";
    const to = kind === "rename" ? join(parentPath(row.path), name) : name;
    if (to === row.path) return;
    if (!(await this.execute(row, { ...fields, to, action: "move" }))) return;
    const target = { root: row.root, path: to };
    await this.after(row, target);
    await this.view.directory(row.root, to);
    await this.view.locate(target);
  }
}
