import { report } from "../../../../contracts/diagnostics/index.js";
import type { Commands } from "../commands/index.js";
import { type Option, picker } from "../commands/palette.js";
import { exportCopy } from "../editor/conflicts/index.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { ok } from "../recovery/browse.js";
import { inventory } from "../recovery/center.js";
import { ask, status } from "../shell/controls.js";

export function privacy(editor: Editor, commands: Commands) {
  const shell = editor.explorer.shell;
  const diagnostics = async () => {
    const data = await request("diagnosticReport", undefined, report);
    const text = JSON.stringify(data, null, 2);
    if (
      (await ask(
        "预览诊断包",
        `仅导出以下 JSON。hostPhysical 为宿主物理字节，不含文件、账号、命令行或会话。\n\n${text}`,
        ["另存 JSON"],
      )) === 0
    )
      await exportCopy(text, { encoding: "utf8", bom: false, ending: "lf" });
  };
  shell.add({
    id: "privacy.export",
    title: "预览并导出脱敏诊断包",
    group: "设置",
    run: diagnostics,
  });
  const open = async () => {
    const data = await inventory();
    const roots = new Set(
      [...data.projects, ...data.drafts, ...(data.history ?? [])].map((r) => r.root),
    );
    const options: Option[] = [
      { title: "预览并导出脱敏诊断包", choose: diagnostics },
      { title: "打开恢复中心", choose: () => shell.run("recovery.center") },
    ];
    for (const root of roots) {
      const title =
        data.projects.find((p) => p.root === root)?.name ??
        editor.project.state.roots.find((p) => p.ticket.root === root)?.name ??
        "历史项目";
      const items: Option[] = [];
      const add = (label: string, hint: string, body: object, loss: string) => {
        items.push({
          title: label,
          hint,
          choose: async () => {
            if (
              (await ask(
                "删除这条本地记录？",
                [
                  title,
                  label,
                  hint,
                  loss,
                  "无法撤销。不会删除项目文件、账号或 CLI 自身历史。",
                ].join("\n"),
                ["确认删除"],
              )) !== 0
            )
              return;
            await request("forgetRecord", body, ok);
            await commands.update();
            status("已清除所选记录");
            await open();
          },
        });
      };
      for (const r of data.projects.filter((r) => r.root === root))
        add(
          "最近打开",
          r.name,
          { kind: "recent", id: r.id, root },
          "只移除此根的入口，保留其他根。",
        );
      for (const d of data.drafts.filter((d) => d.root === root))
        add(
          `未保存 · ${d.path}`,
          `${d.size} B · ${new Date(d.at).toLocaleString()}`,
          { kind: "draft", id: d.id, root, version: d.documentVersion },
          "此副本可能是唯一未保存的内容，请先在恢复中心核对。",
        );
      for (const h of data.history ?? []) {
        if (h.root !== root) continue;
        add(
          h.baseline ? "会话前像" : h.complete ? "批量改动" : "中断批次",
          `${h.count} 项 · ${new Date(h.at).toLocaleString()}`,
          { kind: "history", root, id: h.id, revision: h.revision, baseline: h.baseline },
          "将失去对应的核对与撤销依据。活跃会话需先结束。",
        );
      }
      options.push({
        title: `${title} · ${root.slice(-6)}`,
        hint: `${items.length} 条记录`,
        choose: () => picker(`${title} · 选择单条记录查看详情`, items),
      });
    }
    if (!data.history) await ask("改动记录不可用", "保留原件，未清理无法识别的记录。", []);
    picker("本机数据 · 不含 CLI 历史", options);
  };
  shell.add({
    id: "privacy.open",
    title: "本机数据与隐私 · 按项目清理",
    group: "设置",
    keywords: "缓存 历史 最近 诊断",
    run: open,
  });
}
