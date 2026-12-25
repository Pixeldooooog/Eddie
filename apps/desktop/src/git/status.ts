import { number, string } from "../../../../contracts/files/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { element, node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import type { Row } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { act, control, dialog, report, status } from "../shell/controls.js";

export type Entry = {
  path: string;
  old: string | null;
  index: string;
  work: string;
  conflict: boolean;
  submodule: boolean;
};
export type GitStatus = { branch: string; head: string | null; entries: Entry[]; skipped: number };
export function gitStatus(v: unknown): v is GitStatus | null {
  return (
    v === null ||
    (object(v) &&
      string(v.branch) &&
      (v.head === null || string(v.head)) &&
      number(v.skipped) &&
      Array.isArray(v.entries) &&
      v.entries.length <= 100000 &&
      v.entries.every(
        (x) =>
          object(x) &&
          string(x.path) &&
          (x.old === null || string(x.old)) &&
          string(x.index) &&
          string(x.work) &&
          typeof x.conflict === "boolean" &&
          typeof x.submodule === "boolean",
      ))
  );
}
export function inspect<T>(root: Root, repo: string, query: object, valid: (v: unknown) => v is T) {
  return request("git", { ticket: root.ticket, repo, query }, valid);
}
export function mark(item: Entry) {
  return item.conflict ? "冲突" : `${item.index}${item.work}`;
}
export function details(item: Entry) {
  const flags = [
    item.index !== "." ? `暂存 ${item.index}` : "",
    item.work === "?" ? "未跟踪" : item.work !== "." ? `工作树 ${item.work}` : "",
    item.submodule ? "子模块" : "",
    item.old ? `原名 ${item.old}` : "",
  ];
  return flags.filter(Boolean).join(" · ");
}
export class GitState {
  private cached = new Map<string, Map<string, Entry>>();
  private current: GitStatus | null = null;
  private attempts = new Map<string, number>();
  private readonly badge = control("Git", () => this.show(), "branch");
  show = () => this.files();
  constructor(readonly editor: Editor) {
    const { explorer, project } = editor;
    const previous = explorer.decorate;
    explorer.decorate = (row, item) => {
      previous(row, item);
      this.decorate(row, item);
    };
    element("system-info").append(this.badge);
    this.badge.hidden = true;
    explorer.shell.add({
      id: "git.refresh",
      title: "刷新 Git 状态",
      group: "Git",
      run: () => this.refresh(),
    });
    explorer.shell.add({
      id: "git.status",
      title: "暂存区与工作树",
      group: "Git",
      run: () => this.files(),
    });
    project.watch((kind, old) => {
      if (project.generation !== old.generation) {
        this.cached.clear();
        this.attempts.clear();
      }
      if (kind !== "active" || old.roots.length > 1) {
        this.badge.hidden = true;
        this.current = null;
        this.refresh().catch(report);
      }
    });
    let timer = 0;
    const reload = () => {
      clearTimeout(timer);
      timer = window.setTimeout(() => act(() => this.refresh()), 550);
    };
    editor.onSaved.add(reload);
    window.addEventListener("focus", reload);
    window.addEventListener(
      "pagehide",
      () => {
        clearTimeout(timer);
        window.removeEventListener("focus", reload);
      },
      { once: true },
    );
  }
  private decorate(row: Row, item: HTMLElement) {
    const file = this.cached.get(row.root.ticket.token)?.get(row.path);
    if (!file) return;
    const badge = node("span", "git-mark push", mark(file));
    badge.title = details(file);
    if (file.conflict || file.work === "D" || file.index === "D") badge.classList.add("danger");
    item.append(badge);
    item.title = `${item.title} · ${badge.title}`;
  }
  async refresh(root = this.editor.project.root) {
    if (!root?.trusted || root.singleFile) return null;
    const key = root.ticket.token;
    const seq = (this.attempts.get(key) ?? 0) + 1;
    this.attempts.set(key, seq);
    const result = await inspect(root, "", { action: "status" }, gitStatus);
    if (seq !== this.attempts.get(key) || !this.editor.project.rootFor(root.ticket))
      throw "workspace.expired";
    this.cached.set(key, new Map(result?.entries.map((e) => [e.path, e])));
    this.editor.explorer.paint(true);
    if (this.editor.project.root?.ticket.token === key) {
      this.current = result;
      this.badge.hidden = !result;
      if (result) {
        this.badge.textContent = `⑂ ${result.branch === "(detached)" ? result.head?.slice(0, 8) : result.branch} · ${result.entries.length}`;
        this.badge.title = `Git · ${result.entries.length} 个改动，跳过 ${result.skipped} 项`;
      }
    }
    return result;
  }
  get state() {
    return this.current;
  }
  async files() {
    const root = this.editor.project.root;
    if (!root?.trusted) throw "workspace.untrusted";
    const data = await this.refresh(root);
    if (!data?.entries.length) {
      status(data ? "没有工作树或暂存区改动" : "当前根不是 Git 仓库");
      return;
    }
    picker(
      "Git · 暂存区与工作树",
      data.entries.slice(0, 1500).flatMap((e) => {
        const options = [];
        if (e.index !== ".")
          options.push({
            title: e.path,
            hint: "HEAD → 暂存区",
            choose: () => this.diff(root, e, true),
          });
        if (e.work !== ".")
          options.push({
            title: e.path,
            hint: e.work === "?" ? "未跟踪" : "暂存区 → 工作树",
            choose: () => this.diff(root, e, false),
          });
        return options;
      }),
    );
  }
  async diff(root: Root, file: Entry, staged: boolean, repo = "") {
    const path = repo ? `${repo}/${file.path}` : file.path;
    const open = () => this.editor.open({ root, path, pin: true, focus: true });
    if (file.work === "?" && !staged) return open();
    const text = await inspect(root, repo, { action: "diff", path: file.path, staged }, string);
    this.editor.project.check(root.ticket);
    const { box, content } = dialog(
      `${staged ? "HEAD → 暂存区" : "暂存区 → 工作树"} · ${file.path}`,
      "comparison",
    );
    const body = node("pre", "git-diff", text || details(file));
    body.tabIndex = 0;
    content.append(
      body,
      control("转到文件", () => {
        box.close();
        return open();
      }),
    );
    box.showModal();
  }
}
