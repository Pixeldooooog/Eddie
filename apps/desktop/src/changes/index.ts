import {
  type Comparison,
  comparison,
  type Item,
  kinds,
  origins,
  overview,
  preview,
} from "../../../../contracts/changes/index.js";
import { describe } from "../../../../contracts/commands/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import { keyOf, parentPath } from "../explorer/branches.js";
import type { Agents, Session } from "../panels/index.js";
import { act, ask, control, report, status } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { Batches } from "./apply.js";
import { inspectBlocks } from "./blocks.js";
import { call, info, ok, type RecordInfo } from "./protocol.js";

type Source = { root: Root; record: RecordInfo; title: string; active: boolean; session?: Session };
export function grouped(items: Item[]) {
  const folders = new Map<string, Item[]>();
  for (const row of items) {
    const dir = parentPath(row.path);
    const files = folders.get(dir) ?? [];
    files.push(row);
    folders.set(dir, files);
  }
  return folders;
}
export class Changes {
  send: ((root: Root, item: Comparison, indices: number[]) => void) | undefined;
  readonly batches: Batches;
  readonly page: HTMLElement;
  private header = node("div", "bar");
  private body = node("div", "fill review-list");
  private sources: Source[] = [];
  private current: Source | undefined;
  private epoch = 0;
  constructor(
    readonly agents: Agents,
    readonly sidebar: Sections,
  ) {
    const { editor, shell, project } = agents;
    this.page = sidebar.add("changes", "改动", () => this.reload());
    this.page.append(this.header, this.body);
    this.batches = new Batches(editor);
    this.batches.changed.add(() => this.reload());
    agents.beforeStart.add(async (root) => {
      let record: RecordInfo;
      try {
        record = await this.begin(root);
      } catch (e) {
        if (e === "workspace.expired") throw e;
        if (
          (await ask("未能保存改动基线", `${describe(e)}。继续启动将无法按此次会话撤销。`, [
            "仅启动助手",
          ])) !== 0
        )
          throw "command.cancelled";
        return;
      }
      return (session) => {
        if (!session) {
          void call(root, { action: "drop", id: record.id }, ok).catch(() => {});
          return;
        }
        this.add({ session, record, root, title: session.label, active: true });
      };
    });
    agents.onEnd.add((s) => this.finish(s));
    agents.onClose.add((s) => this.finish(s));
    agents.tools.add((s) => [
      control(
        "查看会话期间改动",
        () => {
          this.current = this.sources.find((v) => v.session === s);
          sidebar.select("changes");
        },
        "branch",
        true,
      ),
    ]);
    project.watch((_, old) => {
      if (old.generation !== project.generation) {
        this.sources = [];
        this.current = undefined;
        this.body.replaceChildren();
      }
      this.reload();
    });
    shell.add({
      id: "changes.list",
      title: "会话期间改动",
      group: "改动",
      run: () => sidebar.select("changes"),
    });
    shell.add({
      id: "changes.history",
      title: "操作记录与撤销",
      group: "改动",
      enabled: () => !!project.root?.trusted,
      run: () => project.root && this.batches.history(project.root),
    });
    window.addEventListener("focus", () => this.reload());
    editor.onSaved.add(() => this.reload());
  }
  private async begin(root: Root) {
    const { editor } = this.agents;
    editor.project.check(root.ticket);
    const open = Array.from(editor.docs.values())
      .filter((t) => t.target.root.ticket.token === root.ticket.token)
      .map((t) => t.target.path);
    const record = await call(root, { action: "begin", open }, info);
    editor.project.check(root.ticket);
    return record;
  }
  private add(source: Source) {
    this.sources.unshift(source);
    this.current = source;
    if (this.sources.length > 24) {
      const oldest = this.sources.findLast((v) => !v.active);
      if (oldest) act(() => this.drop(oldest));
    }
    this.reload();
  }
  private async drop(source: Source) {
    this.sources = this.sources.filter((s) => s !== source);
    if (this.current === source) this.current = undefined;
    this.reload();
    await call(source.root, { action: "drop", id: source.record.id }, ok);
  }
  private finish(s: Session) {
    const source = this.sources.find((v) => v.session === s);
    if (!source?.active) return;
    source.active = false;
    delete source.session;
    call(source.root, { action: "end", id: source.record.id }, ok)
      .then(() => this.reload())
      .catch(report);
  }
  private async reset(root: Root, existing?: Source) {
    const answer = await ask(
      existing ? "重新记录比较起点？" : "记录比较起点？",
      "将当前磁盘内容作为基线。只保留大小限制内的普通文本，非 Git 项目仅记录已打开的文件，未保存内容始终独立。",
      ["记录基线"],
    );
    if (answer !== 0) return;
    const session = existing?.session;
    if (existing) await this.drop(existing);
    const record = await this.begin(root);
    this.add({
      record,
      root,
      title: session?.label ?? `手动 · ${root.name}`,
      active: true,
      ...(session ? { session } : {}),
    });
  }
  private reload() {
    ++this.epoch;
    if (this.sidebar.active === "changes") act(() => this.paint(this.epoch));
  }
  private async paint(epoch: number) {
    const root = this.agents.project.root;
    this.header.replaceChildren();
    if (!root || root.singleFile || !root.trusted) {
      this.body.replaceChildren(
        node("p", "hint", "打开并信任项目文件夹后，可从助手面板或此处记录改动。"),
      );
      return;
    }
    const choices = this.sources.filter((s) => s.root.ticket.token === root.ticket.token);
    const source = this.current && choices.includes(this.current) ? this.current : choices[0];
    const select = node("select", "fill");
    select.title = "比较起点";
    select.setAttribute("aria-label", select.title);
    for (const s of choices) {
      const option = node("option", "", s.title + (s.active ? "" : " · 已停止"));
      option.value = s.record.id;
      option.selected = s === source;
      select.append(option);
    }
    select.onchange = () => {
      this.current = choices.find((s) => s.record.id === select.value);
      this.reload();
    };
    this.header.append(
      select,
      control("刷新改动", () => this.reload(), "refresh", true),
      control("操作记录与撤销", () => this.batches.history(root), "history", true),
    );
    this.body.replaceChildren();
    if (!source) {
      this.body.append(
        node("p", "hint", "新建助手面板时自动记录起点。也可以手动记录，再比较此后的文件变化。"),
        control("记录当前基线", () => this.reset(root), "add"),
      );
      return;
    }
    const copy = node("div", "review-info");
    copy.append(
      node(
        "p",
        "",
        `${source.record.git ? "项目根 · Git" : "非 Git · 仅已打开文件"} · ${new Date(source.record.at).toLocaleTimeString()}`,
      ),
      node("p", "", "按时间比较，无法判断具体作者。"),
    );
    const row = node("div", "hstack");
    if (source.active) row.append(control("重新记录", () => this.reset(root, source)));
    if (!source.session)
      row.append(
        control("移除基线", async () => {
          if (
            (await ask("移除比较起点？", "会删除此基线的本地副本，不会改动项目文件。", [
              "移除",
            ])) === 0
          )
            await this.drop(source);
        }),
      );
    row.append(control("返回文件树", () => this.sidebar.select("files"), undefined, false, "push"));
    copy.append(row);
    this.body.append(copy);
    const pending = node("p", "hint", "核对改动中…");
    this.body.append(pending);
    try {
      const result = await call(root, { action: "overview", id: source.record.id }, overview);
      if (epoch !== this.epoch || result.id !== source.record.id) return;
      pending.remove();
      if (result.reset) {
        this.body.append(
          node("p", "hint", "分支或提交已改变。请重新记录起点，旧基线不再用于撤销。"),
        );
        return;
      }
      if (result.skipped)
        copy.append(node("p", "", `${result.skipped} 项受保护、忽略或超出限制。`));
      if (!result.items.length) this.body.append(node("p", "hint", "尚未发现变化"));
      let index = 0;
      const more = control("继续显示", () => draw());
      const draw = () => {
        more.remove();
        const slice = result.items.slice(index, index + 200);
        index += slice.length;
        for (const [dir, items] of grouped(slice)) {
          const group = node("details", "change-folder");
          group.open = true;
          group.append(node("summary", "truncate", dir || root.name));
          for (const item of items) {
            const b = control(
              item.path.split("/").at(-1) ?? item.path,
              () => this.compare(source, item),
              "file",
              false,
              "change-row",
            );
            b.title = [item.path, item.old ? `原名 ${item.old}` : "", item.reason ?? ""]
              .filter(Boolean)
              .join("\n");
            b.append(
              node("small", "push", kinds[item.kind]),
              node(
                "small",
                "change-origin",
                origins[item.origin] +
                  (item.prior && item.origin !== "earlier" ? " · 原有修改" : ""),
              ),
            );
            group.append(b);
          }
          this.body.append(group);
        }
        if (index < result.items.length) this.body.append(more);
      };
      draw();
    } catch (e) {
      if (epoch === this.epoch) pending.textContent = describe(e);
    }
  }
  private async compare(source: Source, item: Item) {
    const { editor } = this.agents;
    const {
      root,
      record: { id },
    } = source;
    const path = item.path;
    const sample = await call(root, { action: "compare", id, path }, comparison);
    editor.project.check(root.ticket);
    const tab = editor.docs.get(keyOf({ root, path }));
    const action = sample.disk ? "预览撤销" : "预览恢复";
    const [choice] = await inspectBlocks([sample], {
      title: `${source.title} · ${origins[item.origin]}`,
      message: [
        item.old ? `原名 ${item.old}` : "",
        sample.reason ?? "左侧为比较起点，右侧为当前磁盘。",
        tab?.dirty ? "本地未保存内容另行比较。" : "",
      ]
        .filter(Boolean)
        .join(" "),
      ...(sample.reversible ? { action } : {}),
      ...(this.send && sample.hunks.length
        ? { send: (row: Comparison, indices: number[]) => this.send?.(root, row, indices) }
        : {}),
      ...(item.kind !== "deleted"
        ? {
            edit: (line: number) =>
              act(() => editor.open({ root, path, line, pin: true, origin: "changes" })),
          }
        : {}),
      ...(tab ? { conflict: () => act(() => editor.showConflict?.(tab)) } : {}),
    });
    if (!choice || !sample.reversible) return;
    try {
      const plan = await call(
        root,
        { action: "revert", id, sample, blocks: choice.hunks },
        preview,
      );
      await this.batches.review(root, plan, action);
    } catch (e) {
      if (e === "change.conflict") status("比较后文件已变化，请重新核对");
      throw e;
    } finally {
      this.reload();
    }
  }
}
