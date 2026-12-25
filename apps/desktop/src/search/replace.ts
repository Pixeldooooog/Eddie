import { type Preview, preview } from "../../../../contracts/changes/index.js";
import { string } from "../../../../contracts/files/index.js";
import { object } from "../../../../contracts/workspace/index.js";
import type { Batches } from "../changes/apply.js";
import { call, ok } from "../changes/protocol.js";
import { node } from "../dom.js";
import { act, ask, control, field, status } from "../shell/controls.js";
import type { Search } from "./index.js";

function result(v: unknown): v is { plan: Preview | null; skipped: string[] } {
  return (
    object(v) &&
    (v.plan === null || preview(v.plan)) &&
    Array.isArray(v.skipped) &&
    v.skipped.length <= 200 &&
    v.skipped.every(string)
  );
}
export function replace(search: Search, batches: Batches) {
  const { project, shell } = search.explorer;
  const input = field("替换为", "替换为 · 留空删除匹配项");
  input.title = "正则搜索时可用 $1 引用捕获组，$$ 插入美元符号";
  const row = node("div", "hstack");
  const submit = control("预览替换", () => start());
  row.append(input, submit);
  search.tools.append(row);
  search.modeChanged.add((files) => {
    row.hidden = files;
  });
  project.watch((kind, old) => {
    if (kind === "active" || old.generation !== project.generation) input.value = "";
  });
  shell.add({
    id: "search.replace",
    title: "在项目中替换",
    group: "文件",
    run: () => {
      search.show(false);
      if (search.input.value) input.focus();
    },
  });
  input.onkeydown = (e) => {
    if (!e.isComposing && e.key === "Enter") {
      e.preventDefault();
      act(start);
    }
  };
  async function start() {
    if (submit.disabled) return;
    const complete = search.completed;
    if (!complete) {
      status("请先完成正文搜索。结果过多时请缩小范围或继续加载。");
      return;
    }
    const { root, query } = complete;
    project.check(root.ticket);
    if (!root.trusted || root.singleFile) {
      status("批量替换需要受信任的项目文件夹。单文件请使用编辑区的查找替换。");
      return;
    }
    const hits = search.results.items.map(({ hit }) => hit);
    if (new Set(hits.map((h) => h.path)).size > 200) {
      status("一次最多替换 200 个文件，请限制子目录或调整关键词");
      return;
    }
    const replacement = input.value;
    submit.disabled = true;
    let pending: Preview | null = null;
    try {
      const { plan, skipped } = await call(
        root,
        { action: "replace", query, hits, replacement },
        result,
      );
      pending = plan;
      const current = () =>
        search.completed === complete &&
        input.value === replacement &&
        project.root?.ticket.token === root.ticket.token;
      if (!current()) throw "command.stale";
      if (skipped.length) {
        const details = `未保存、敏感、受限或内容相同，以下 ${skipped.length} 个文件不写入。\n\n${skipped.join("\n")}`;
        if ((await ask("已排除部分文件", details, plan ? ["预览其余改动"] : ["知道了"])) !== 0)
          return;
        if (!current()) throw "command.stale";
      }
      if (!plan) {
        status("没有可替换的内容");
        return;
      }
      pending = null;
      const receipt = await batches.review(root, plan, `替换 · ${plan.items.length} 个文件`);
      if (receipt && current()) search.show(false);
    } finally {
      submit.disabled = false;
      if (pending) void call(root, { action: "cancel", id: pending.id }, ok).catch(() => {});
    }
  }
}
