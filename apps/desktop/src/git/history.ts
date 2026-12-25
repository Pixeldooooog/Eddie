import { string } from "../../../../contracts/files/index.js";
import {
  type Branch,
  blame,
  branch,
  type Commit,
  commit,
} from "../../../../contracts/tools/index.js";
import { type Option, picker } from "../commands/palette.js";
import { node } from "../dom.js";
import { control, dialog, status } from "../shell/controls.js";
import type { Repository } from "./operations.js";
import type { PatchAction } from "./status.js";

const commits = (v: unknown): v is Commit[] =>
  Array.isArray(v) && v.length <= 100 && v.every(commit);
const branches = (v: unknown): v is Branch[] =>
  Array.isArray(v) && v.length <= 10000 && v.every(branch);
const caption = (c: Commit) =>
  `${c.hash.slice(0, 8)} · ${c.author} · ${new Date(c.at * 1000).toLocaleDateString()}`;

export class History {
  patch: PatchAction | undefined;
  send: ((repo: Repository, commit: Commit) => unknown) | undefined;
  async detail(repo: Repository, item: Commit) {
    const patch = await repo.read({ action: "detail", hash: item.hash }, string);
    const { box, content } = dialog(caption(item), "comparison");
    const view = node("pre", "git-diff", patch);
    view.tabIndex = 0;
    content.append(view);
    if (this.patch) content.append(this.patch(repo.root, view, box));
    if (this.send)
      content.append(
        control(
          "插入这次提交的摘要",
          () => {
            box.close();
            return this.send?.(repo, item);
          },
          "send",
        ),
      );
    box.showModal();
    view.focus();
  }
  async log(repo: Repository, path?: string, skip = 0) {
    const items = await repo.read({ action: "history", path: path ?? null, skip }, commits);
    if (!items.length) return status("没有更早的提交");
    const options: Option[] = items.map((c) => ({
      title: c.subject,
      hint: caption(c),
      choose: () => this.detail(repo, c),
    }));
    if (items.length === 100)
      options.push({ title: "更早的提交", choose: () => this.log(repo, path, skip + 100) });
    picker(path ? `历史 · ${path}` : "本地提交历史", options);
  }
  async branch(repo: Repository) {
    const items = await repo.read({ action: "branches" }, branches);
    picker(
      "本地分支",
      items.map((b) => ({
        title: b.name,
        hint: b.current ? "当前分支" : b.occupied ? "其他工作树使用中" : b.hash.slice(0, 8),
        choose: () =>
          b.current || b.occupied ? status("分支正在使用中") : repo.switchBranch(b.name),
      })),
    );
  }
  async line(repo: Repository) {
    const { current: tab, view } = repo.editor;
    if (!tab || !view || tab.target.root.ticket.token !== repo.root.ticket.token)
      throw "file.invalidPath";
    const path = repo.here(tab.target.path);
    repo.check(path);
    const line = view.state.doc.lineAt(view.state.selection.main.head).number;
    const row = await repo.read({ action: "blame", path, line }, blame);
    repo.check(path);
    if (/^0+$/.test(row.commit.hash)) return status("当前行尚未提交");
    picker(`${path}:${line} · ${row.commit.author}`, [
      {
        title: row.commit.subject,
        hint: caption(row.commit),
        choose: () => this.detail(repo, row.commit),
      },
      { title: "查看文件历史", hint: row.path, choose: () => this.log(repo, path) },
    ]);
  }
}
