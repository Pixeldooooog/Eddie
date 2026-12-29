import { phases } from "../../../../contracts/changes/index.js";
import { number, string } from "../../../../contracts/files/index.js";
import { object } from "../../../../contracts/workspace/index.js";
import { type Option, picker } from "../commands/palette.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { ask, status } from "../shell/controls.js";
import { inspect, type Summary, summaries } from "./browse.js";

type History = {
  revision: string;
  id: string;
  root: string;
  at: number;
  count: number;
  complete: boolean;
  baseline: boolean;
};
type Project = { id: string; root: string; name: string };
type Center = { version: 1; drafts: Summary[]; projects: Project[]; history: History[] | null };
function valid(v: unknown): v is Center {
  return (
    object(v) &&
    v.version === 1 &&
    summaries(v.drafts) &&
    Array.isArray(v.projects) &&
    v.projects.length <= 640 &&
    v.projects.every((p) => object(p) && string(p.id) && string(p.name) && string(p.root)) &&
    (v.history === null ||
      (Array.isArray(v.history) &&
        v.history.length <= 192 &&
        v.history.every(
          (h) =>
            object(h) &&
            string(h.revision) &&
            string(h.root) &&
            string(h.id) &&
            number(h.at) &&
            number(h.count) &&
            typeof h.complete === "boolean" &&
            typeof h.baseline === "boolean",
        )))
  );
}
export function inventory() {
  return request("recoveryCenter", undefined, valid);
}
const observed = {
  target: "与目标一致",
  original: "与原始内容一致",
  missing: "文件缺失",
  different: "另有变化",
  unknown: "无法读取",
};
type Check = { phase: keyof typeof phases; path: string; observed: keyof typeof observed };
const checks = (v: unknown): v is Check[] =>
  Array.isArray(v) &&
  v.length <= 200 &&
  v.every(
    (c) =>
      object(c) &&
      string(c.path) &&
      string(c.phase) &&
      Object.hasOwn(phases, c.phase) &&
      string(c.observed) &&
      Object.hasOwn(observed, c.observed),
  );
export function center(editor: Editor) {
  const { project } = editor;
  editor.explorer.shell.add({
    id: "recovery.center",
    title: "恢复中心 · 所有项目",
    group: "文件",
    keywords: "未保存 副本 中断 批量",
    run: async () => {
      const data = await inventory();
      const rows: Option[] = [];
      const items = [
        ...data.drafts,
        ...(data.history ?? []).filter((r) => !r.baseline && !r.complete),
      ];
      if (!data.history)
        await ask(
          "改动记录不可用",
          "可能有损坏或不支持的版本。保留原件，仍可核对未保存的副本。",
          [],
        );
      for (const row of items.sort((a, b) => b.at - a.at)) {
        const known = data.projects.find((p) => p.root === row.root);
        const find = () => project.state.roots.find((r) => r.ticket.root === row.root);
        const title = find()?.name ?? known?.name ?? `未打开项目 ${row.root.slice(-6)}`;
        rows.push({
          title: `${title} · ${"path" in row ? row.path : `批次中断 · ${row.count} 项`}`,
          hint: new Date(row.at).toLocaleString(),
          choose: async () => {
            let root = find();
            if (!root) {
              if (
                (await ask("重新授权项目", `${title}\n切换前会检查未保存内容。`, [
                  known ? "打开最近项目" : "选择原项目",
                ])) !== 0
              )
                return;
              if (known) await project.change("reopen", { id: known.id });
              else await project.change("choose", { append: true });
              root = find();
              if (!root) {
                status("未匹配原项目，记录已保留");
                return;
              }
            }
            if ("path" in row) return inspect(editor, root, row);
            const result = await request("reconcile", { ticket: root.ticket, id: row.id }, checks);
            await ask(
              "只读核对 · 不重放操作",
              [
                "写入记录与当前磁盘分列。内容一致不能证明写入者。",
                ...result.map((c) => `${c.path} · ${phases[c.phase]} · ${observed[c.observed]}`),
              ].join("\n"),
              [],
            );
          },
        });
      }
      if (!rows.length) {
        status(data.history ? "没有待恢复的副本或批次" : "改动记录不可用");
        return;
      }
      picker("恢复中心", rows);
    },
  });
}
