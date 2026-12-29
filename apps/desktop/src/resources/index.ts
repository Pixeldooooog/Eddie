import { type Lease, lease } from "../../../../contracts/languages/index.js";
import { object } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { Services } from "../intelligence/session.js";
import { lsp } from "../intelligence/session.js";
import { request } from "../ipc.js";
import { ask, control, dialog, status } from "../shell/controls.js";

type Row = {
  kind: string;
  root: string | null;
  pid: number | null;
  memory: { physical: number; rss: number; started: string } | null;
  lease: Lease | null;
  documents: number;
  idle: number | null;
  busy: boolean;
  sleeping: boolean;
};
type Snapshot = { version: 1; at: number; pressure: boolean | null; rows: Row[] };
function valid(v: unknown): v is Snapshot {
  return (
    object(v) &&
    v.version === 1 &&
    (v.pressure === null || typeof v.pressure === "boolean") &&
    Number.isSafeInteger(v.at) &&
    Array.isArray(v.rows) &&
    v.rows.length < 512 &&
    v.rows.every(
      (r) =>
        object(r) &&
        typeof r.kind === "string" &&
        (r.root === null || typeof r.root === "string") &&
        (r.pid === null || Number.isSafeInteger(r.pid)) &&
        (r.memory === null ||
          (object(r.memory) &&
            Number.isSafeInteger(r.memory.physical) &&
            Number.isSafeInteger(r.memory.rss) &&
            typeof r.memory.started === "string")) &&
        (r.lease === null || lease(r.lease)) &&
        Number.isSafeInteger(r.documents) &&
        (r.idle === null || Number.isSafeInteger(r.idle)) &&
        typeof r.sleeping === "boolean" &&
        typeof r.busy === "boolean",
    )
  );
}
const mib = (n: number) => `${(n / 1048576).toFixed(1)} MiB`;
export function resources(services: Services) {
  const { editor } = services;
  const project = editor.project;
  const open = async () => {
    const { box, content } = dialog("资源与语言服务", "settings");
    const list = node("div", "settings-list");
    const stamp = node("p", "muted");
    const reload = async () => {
      const data = await request("resources", undefined, valid);
      if (!box.open) return;
      stamp.textContent = `${new Date(data.at).toLocaleTimeString()} · 当前窗口直属进程与共享宿主，按物理占用排序。未含系统代管 WebView 及孙进程。`;
      stamp.textContent +=
        data.pressure === null
          ? " 内存压力未知。"
          : data.pressure
            ? " 内存压力高，空闲服务提前回收。"
            : " 内存压力正常。";
      list.replaceChildren();
      for (const row of data.rows) {
        const root = project.state.roots.find((r) => r.ticket.root === row.root);
        const line = node("div", "setting");
        const label = node("div", "setting-name");
        label.append(node("strong", "", row.kind), node("span", "muted", root?.name ?? "共享"));
        const stats = node("div", "hstack");
        stats.append(node("span", "", row.memory ? mib(row.memory.physical) : "未取得"));
        const lease = row.lease;
        let note = row.sleeping
          ? "已休眠 · 打开对应文档并用语言工具重新连接"
          : row.busy
            ? "忙碌，暂不可操作"
            : "受保护 · 不在此终止";
        if (lease && root && !row.busy) {
          note = `${row.documents} 份文档 · 空闲 ${row.idle} 秒${row.documents ? "" : " · 240 秒回收"}`;
          const stop = async (restart: boolean) => {
            const tab = editor.current;
            if (restart && (!tab || services.get(tab)?.lease.id !== lease.id))
              throw "command.stale";
            if (
              (await ask(
                restart ? "重启语言服务" : "释放语言服务",
                `${root.name} · ${lease.server}\n将断开此服务的所有文档。保留编辑内容，其他文档按需重连。`,
                [restart ? "断开后重新连接" : "释放"],
              )) !== 0
            )
              return;
            project.check(root.ticket);
            await lsp(root.ticket, { action: "releaseIdle", lease }, (v): v is true => v === true);
            services.forget(lease.id);
            if (restart && tab && editor.current === tab) await services.connect(tab);
            else status(`已释放 ${lease.server}`);
            await reload();
          };
          stats.append(control("释放", () => stop(false)));
          if (editor.current && services.get(editor.current)?.lease.id === lease.id)
            stats.append(control("重启", () => stop(true)));
        }
        const detail = node(
          "p",
          "setting-layers",
          `PID ${row.pid ?? "—"} · RSS ${row.memory ? mib(row.memory.rss) : "未知"} · ${note}`,
        );
        line.append(label, stats, detail);
        list.append(line);
      }
    };
    content.append(control("重新采样", reload), stamp, list);
    box.showModal();
    await reload();
  };
  editor.explorer.shell.add({
    id: "resources.open",
    title: "资源与语言服务",
    group: "视图",
    keywords: "进程 内存 占用 释放 重启",
    run: open,
  });
}
