import type { Batches } from "../changes/apply.js";
import { node } from "../dom.js";
import { act, control, query } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { History } from "./history.js";
import { Repository } from "./operations.js";
import { details, type Entry, type GitState, gitStatus } from "./status.js";

export class GitTools {
  readonly history = new History();
  private readonly page: HTMLElement;
  private readonly list = node("div", "fill review-list");
  private prefix = "";
  private generation = 0;
  constructor(
    readonly git: GitState,
    readonly batches: Batches,
    readonly sidebar: Sections,
  ) {
    const { editor } = git;
    const { shell } = editor.explorer;
    const show = () => sidebar.select("git");
    git.show = async () => show();
    this.page = sidebar.add("git", "Git", () => act(() => this.reload()));
    const tools = node("div", "bar git-tools");
    const root = control("仓库", () => this.choose());
    root.dataset.focus = "";
    const log = () => this.history.log(this.repo());
    const branch = () => this.history.branch(this.repo());
    const commit = () => this.repo().commit();
    const line = () => this.history.line(this.repo());
    tools.append(
      root,
      control("分支", branch),
      control("历史", log),
      control("刷新", () => this.reload(), "refresh", true, "push"),
    );
    this.page.append(tools, this.list);
    for (const [id, title, run] of [
      ["source", "打开 Git 面板", show],
      ["log", "查看提交历史", log],
      ["branch", "切换本地分支", branch],
      ["blame", "查看当前行作者 · Blame", line],
      ["commit", "预览并提交暂存内容", commit],
      ["repository", "选择当前根内的 Git 仓库", () => this.choose()],
    ] as const)
      shell.add({ id: `git.${id}`, group: "Git", title, run });
    editor.project.watch(() => {
      this.prefix = "";
      this.generation++;
      this.list.replaceChildren();
      if (!this.page.hidden) act(() => this.reload());
    });
    batches.changed.add(() => {
      if (!this.page.hidden) act(() => this.reload());
    });
    editor.onSaved.add(() => {
      if (!this.page.hidden) act(() => this.reload());
    });
  }
  private repo() {
    const root = this.git.editor.project.root;
    if (!root?.trusted || root.singleFile) throw "workspace.untrusted";
    return new Repository(root, this.prefix, this.batches, () => {
      this.git.editor.explorer.reload();
      act(() => this.git.refresh(root));
      if (!this.page.hidden) act(() => this.reload());
    });
  }
  private async choose() {
    const { root } = this.repo();
    const target = this.git.editor.explorer.focused;
    const path =
      target?.entry.kind === "directory" && target.root === root ? target.path : this.prefix;
    const result = await query(
      "选择 Git 仓库",
      path,
      "填写当前项目内的仓库相对目录，留空使用项目根。",
    );
    this.git.editor.project.check(root.ticket);
    this.prefix = result;
    this.sidebar.select("git");
  }
  private row(repo: Repository, e: Entry, staged: boolean) {
    const item = node("div", "hstack git-row");
    const link = control(e.path, () =>
      e.conflict ? repo.resolve(e.path) : this.git.diff(repo.root, e, staged, repo.repo),
    );
    link.title = `${e.path} · ${details(e)}`;
    item.append(node("small", "muted", e.conflict ? "!" : staged ? e.index : e.work), link);
    if (!e.submodule) {
      if (e.work !== "D") item.append(control("打开文件", () => repo.open(e.path), "edit", true));
      item.append(
        control(e.conflict ? "标记已解决" : staged ? "取消暂存" : "暂存", () =>
          repo.stage(e, staged),
        ),
      );
    }
    return item;
  }
  private async reload() {
    const seq = ++this.generation;
    const { root } = this.git.editor.project;
    if (!root?.trusted || root.singleFile) {
      this.list.replaceChildren(node("p", "hint", "打开并信任项目目录以使用 Git。"));
      return;
    }
    const repo = this.repo();
    const data = await repo.read({ action: "status" }, gitStatus);
    if (seq !== this.generation) return;
    if (!data) {
      this.list.replaceChildren(node("p", "hint", "此目录没有 Git 仓库。可以选择嵌套仓库。"));
      return;
    }
    const info = node("div", "review-info");
    info.append(
      node("div", "truncate", `${root.name}${repo.repo ? `/${repo.repo}` : ""}`),
      node("strong", "", `⑂ ${data.branch} · ${data.head?.slice(0, 8) ?? "空仓库"}`),
    );
    const commands = node("div", "hstack");
    commands.append(
      control("预览提交", () => repo.commit()),
      control("当前行作者", () => this.history.line(repo)),
    );
    info.append(commands);
    this.list.replaceChildren(info);
    if (data.skipped) this.list.append(node("p", "hint", `已跳过 ${data.skipped} 项不支持的路径`));
    if (!data.entries.length) this.list.append(node("p", "hint", "工作树干净"));
    for (const [label, staged, items] of [
      ["冲突", false, data.entries.filter((e) => e.conflict)],
      ["暂存区", true, data.entries.filter((e) => !e.conflict && e.index !== ".")],
      ["工作树", false, data.entries.filter((e) => !e.conflict && e.work !== ".")],
    ] as const) {
      if (!items.length) continue;
      const group = node("details", "change-folder");
      group.open = true;
      group.append(node("summary", "", `${label} · ${items.length}`));
      let start = 0;
      const next = control("继续显示", () => more());
      const more = () => {
        next.remove();
        for (const e of items.slice(start, start + 100)) group.append(this.row(repo, e, staged));
        start += 100;
        if (start < items.length) group.append(next);
      };
      more();
      this.list.append(group);
    }
  }
}
