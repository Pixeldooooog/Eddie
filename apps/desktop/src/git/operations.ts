import { opened } from "../../../../contracts/documents/index.js";
import { string } from "../../../../contracts/files/index.js";
import { type Entry, type Plan, plan, stage } from "../../../../contracts/tools/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import type { Batches } from "../changes/apply.js";
import { inspectBlocks } from "../changes/blocks.js";
import { ok } from "../changes/protocol.js";
import { node } from "../dom.js";
import { keyOf } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { ask, control, dialog, field, status } from "../shell/controls.js";
import { inspect } from "./status.js";

type Identity = { name: string; email: string };
type Sides = { base: string | null; ours: string | null; theirs: string | null };
function sides(x: unknown): x is Sides {
  return object(x) && [x.base, x.ours, x.theirs].every((value) => value === null || string(value));
}
function identity(x: unknown): x is Identity {
  return object(x) && string(x.name) && string(x.email);
}

function compose(person: Identity): Promise<Identity & { message: string }> {
  const { box, content } = dialog("提交到本地仓库", "git-compose");
  const name = field("署名", "署名", person.name);
  const email = field("邮箱", "提交邮箱", person.email);
  const message = node("textarea", "");
  message.rows = 6;
  message.placeholder = "提交说明";
  message.setAttribute("aria-label", "提交说明");
  message.spellcheck = false;
  const next = control("预览暂存内容", () => box.close("next"), undefined, false, "primary");
  const check = () => {
    next.disabled = !name.value.trim() || !email.value.includes("@") || !message.value.trim();
  };
  for (const item of [name, email, message]) item.oninput = check;
  check();
  const actions = node("div", "choices");
  actions.append(
    control("取消", () => box.close()),
    next,
  );
  content.append(
    node(
      "p",
      "hint",
      "仅用本次署名，不修改 Git 配置。仅使用仓库本地设置。需要全局规则、签名或钩子时请通过外部 Git 提交。",
    ),
    name,
    email,
    message,
    actions,
  );
  box.showModal();
  message.focus();
  return new Promise((resolve, reject) => {
    box.onclose = () =>
      box.returnValue === "next"
        ? resolve({
            name: name.value.trim(),
            email: email.value.trim(),
            message: message.value.trim(),
          })
        : reject("command.cancelled");
  });
}
function confirmPlan(p: Plan, action: string): Promise<boolean> {
  const { box, content } = dialog(action, "comparison");
  const summary = node(
    "pre",
    "git-diff",
    [`${p.branch} · ${p.head ?? "空仓库"}`, p.summary, "", ...p.files, "", p.diff].join("\n"),
  );
  summary.tabIndex = 0;
  const tools = node("div", "choices");
  const cancel = control("取消", () => box.close());
  tools.append(
    cancel,
    control(action, () => box.close("apply"), undefined, false, "primary"),
  );
  content.append(summary, tools);
  box.showModal();
  cancel.focus();
  return new Promise((resolve) => {
    box.onclose = () => resolve(box.returnValue === "apply");
  });
}
export class Repository {
  constructor(
    readonly root: Root,
    readonly repo: string,
    readonly batches: Batches,
    readonly refresh: () => void,
  ) {}
  get editor() {
    return this.batches.editor;
  }
  at(path: string) {
    return this.repo ? `${this.repo}/${path}` : path;
  }
  here(path: string) {
    const prefix = this.repo ? `${this.repo}/` : "";
    if (!path.startsWith(prefix)) throw "file.invalidPath";
    return path.slice(prefix.length);
  }
  check(path?: string) {
    this.editor.project.check(this.root.ticket);
    if (path) {
      const tab = this.editor.docs.get(keyOf({ root: this.root, path: this.at(path) }));
      if (tab && (tab.dirty || tab.saving || tab.model.isComposing || tab.conflict))
        throw "change.conflict";
    }
  }
  async read<T>(query: object, valid: (v: unknown) => v is T) {
    this.check();
    const data = await inspect(this.root, this.repo, query, valid);
    this.check();
    return data;
  }
  private write<T>(query: object, valid: (v: unknown) => v is T) {
    this.check();
    return request("gitEdit", { ticket: this.root.ticket, repo: this.repo, query }, valid);
  }
  private async approve(id: string, choose: () => Promise<number[] | undefined>) {
    let attempted = false;
    try {
      const chosen = await choose();
      if (!chosen) return;
      attempted = true;
      const result = await this.write({ action: "apply", id, chosen }, string);
      status(result === "index" ? "已更新暂存区" : `Git · ${result}`);
    } finally {
      if (!attempted) await this.write({ action: "cancel", id }, ok).catch(() => {});
      else this.refresh();
    }
  }
  async stage(entry: Entry, unstage: boolean) {
    const { path } = entry;
    this.check(unstage ? undefined : path);
    const p = await this.write({ action: "stage", path, unstage }, stage);
    const title = unstage ? "取消暂存" : p.conflict ? "标记已解决" : "暂存";
    await this.approve(p.id, async () => {
      let chosen: number[] | undefined;
      if (p.whole) {
        const yes = await ask(`${title} · ${path}`, p.detail, [`${title}整文件`]);
        if (yes === 0) chosen = [];
      } else {
        const [pick] = await inspectBlocks(
          [{ path, parent: "", hunks: p.hunks, disk: null, reversible: false, reason: null }],
          {
            title: `${title} · ${path}`,
            message: unstage
              ? "HEAD → 暂存区。所选改动移出暂存区，保留工作树。"
              : "暂存区 → 已保存文件。仅将所选改动加入暂存区。",
            action: `${title}所选`,
          },
        );
        chosen = pick?.hunks;
      }
      this.check(unstage ? undefined : path);
      return chosen;
    });
  }
  async commit() {
    const author = await this.read({ action: "identity" }, identity);
    const data = await compose(author);
    const p = await this.write({ action: "commit", ...data }, plan);
    await this.approve(p.id, async () =>
      (await confirmPlan(p, "提交以上暂存内容")) ? [] : undefined,
    );
  }
  async switchBranch(name: string) {
    const check = () => {
      this.check();
      for (const tab of this.editor.docs.values()) {
        if (
          tab.target.root.ticket.token === this.root.ticket.token &&
          (tab.dirty || tab.model.isComposing || tab.saving)
        )
          throw "git.dirty";
      }
    };
    check();
    const p = await this.write({ action: "switch", name }, plan);
    await this.approve(p.id, async () => {
      if (!(await confirmPlan(p, "切换分支"))) return;
      check();
      return [];
    });
  }
  open(path: string, line = 0) {
    return this.editor.open({ root: this.root, path: this.at(path), pin: true, focus: true, line });
  }
  async resolve(path: string) {
    const items = await this.read({ action: "conflict", path }, sides);
    const target = this.at(path);
    const disk = await request(
      "read",
      { location: { ticket: this.root.ticket, path: target }, mode: "readOnly", encoding: null },
      opened,
    );
    this.check();
    const { box, content } = dialog(`解决冲突 · ${path}`, "comparison");
    const columns = node("div", "git-sides");
    for (const [title, text] of [
      ["共同基线", items.base],
      ["当前版本", items.ours],
      ["合入版本", items.theirs],
    ] as const) {
      const group = node("section", "vstack");
      const body = node("pre", "git-diff", text ?? "此侧文件不存在");
      body.tabIndex = 0;
      group.append(node("strong", "", title), body);
      if (
        title !== "共同基线" &&
        text !== null &&
        disk.kind === "text" &&
        disk.document.format.encoding === "utf8"
      ) {
        group.append(
          control("预览采用此侧", () => {
            this.check(path);
            box.close();
            const { format, disk: rev } = disk.document;
            return this.batches.intents(
              this.root,
              [
                {
                  path: target,
                  disk: rev,
                  format,
                  text: format.bom ? text.replace(/^\uFEFF/, "") : text,
                },
              ],
              "合并到工作树",
            );
          }),
        );
      }
      columns.append(group);
    }
    content.append(
      columns,
      node("p", "hint", "核对并保存合并结果后，再选择「标记已解决」更新暂存区。"),
      control("在编辑器手工合并", () => {
        box.close();
        return this.open(path);
      }),
    );
    box.showModal();
  }
}
