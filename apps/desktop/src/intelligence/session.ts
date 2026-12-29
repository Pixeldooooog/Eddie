import { describe } from "../../../../contracts/commands/index.js";
import {
  type Capability,
  capabilities,
  type Discovery,
  type Document,
  discovery,
  type Lease,
  lease,
} from "../../../../contracts/languages/index.js";
import type { Ticket } from "../../../../contracts/workspace/index.js";
import type { DocumentTab } from "../editor/document.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { ask, report, status } from "../shell/controls.js";

const yes = (v: unknown): v is true => v === true;
export function lsp<T>(ticket: Ticket, query: unknown, valid: (v: unknown) => v is T) {
  return request("lsp", { ticket, query }, valid);
}
export function toolSummary(data: Discovery) {
  const rows = [
    ["语言服务", data.server],
    ["SDK", data.sdk],
    ["格式化", data.formatter],
    ["调试", data.debugger],
  ] as const;
  return rows
    .map(
      ([title, tool]) =>
        `${title}　${tool ? `${tool.name} · ${tool.installed ? "已找到" : "未找到"}` : "没有配置"}`,
    )
    .join("\n");
}
export function connectionSummary(
  trusted: boolean | undefined,
  connected: boolean,
  starting: boolean,
  failure?: string,
) {
  const access = trusted === undefined ? "请先打开项目目录" : trusted ? "已信任" : "未信任";
  const state = connected ? "已连接" : starting ? "连接中" : "当前文件未连接";
  return [
    `项目　${access}`,
    `服务　${state} · 索引进度未知`,
    `最近失败　${failure ? describe(failure) : "无记录"}`,
  ].join("\n");
}
export type Link = {
  lease: Lease;
  ticket: Ticket;
  language: string;
  version: number;
  timer: number;
};
export class Lane {
  private pending = Promise.resolve();
  private count = 0;
  get busy() {
    return this.count > 0;
  }
  async push<T>(run: () => Promise<T>) {
    if (this.count >= 12) throw "service.busy";
    this.count++;
    const result = this.pending.then(run);
    this.pending = result
      .then(
        () => {},
        () => {},
      )
      .finally(() => {
        this.count--;
      });
    return result;
  }
}
export class Services {
  private failures = new WeakMap<DocumentTab, string>();
  private starting = new WeakSet<DocumentTab>();
  inspect(tab: DocumentTab, data: Discovery) {
    this.check(tab);
    if (this.editor.current !== tab || data.language !== tab.language) throw "command.stale";
    const root = this.editor.project.rootFor(tab.location.ticket);
    return (
      toolSummary(data) +
      "\n\n" +
      connectionSummary(
        root?.singleFile ? undefined : root?.trusted,
        !!this.get(tab),
        this.starting.has(tab),
        this.failures.get(tab),
      )
    );
  }
  private record(tab: DocumentTab, error: unknown) {
    if (error === "command.stale" || error === "command.cancelled") return;
    this.failures.set(
      tab,
      typeof error === "string" && describe(error) !== describe(null) ? error : "unknown",
    );
  }
  private links = new Map<DocumentTab, Link>();
  private lanes = new Map<string, Lane>();
  readonly invalidate = new Set<(doc: DocumentTab) => void>();
  readonly updated = new Set<(doc: DocumentTab) => void>();
  constructor(readonly editor: Editor) {
    editor.onClose.add((tab) => this.close(tab));
    editor.onLanguage.add((tab) => {
      this.failures.delete(tab);
      this.close(tab);
    });
    editor.onCommit.add((tab) => this.schedule(tab, false));
    editor.onSaved.add((tab) => this.schedule(tab, true));
    editor.project.watch((_, old) => {
      if (editor.project.generation === old.generation) return;
      for (const tab of this.links.keys()) this.detach(tab);
      this.lanes.clear();
      this.failures = new WeakMap();
    });
  }
  get(tab: DocumentTab) {
    return this.links.get(tab);
  }
  private check(tab: DocumentTab, link?: Link) {
    this.editor.project.check(tab.location.ticket);
    if (
      this.editor.docs.get(tab.key) !== tab ||
      tab.model.isComposing ||
      (link && (this.links.get(tab) !== link || link.language !== tab.language))
    )
      throw "command.stale";
  }
  async discover(tab: DocumentTab) {
    const language = tab.language;
    const data = await lsp(tab.location.ticket, { action: "discover", language }, discovery);
    this.check(tab);
    if (language !== data.language || tab.language !== language) throw "command.stale";
    return data;
  }
  async connect(tab: DocumentTab, info?: Discovery) {
    this.check(tab);
    const existing = this.get(tab);
    if (existing) return existing;
    const data = info ?? (await this.discover(tab));
    if (!data.server?.installed) {
      await ask(
        "语言工具",
        `${toolSummary(data)}\n\n仍可编辑、搜索和使用文件大纲。安装工具后可再次探测。`,
        [],
      );
      throw "command.cancelled";
    }
    const { ticket } = tab.location;
    const project = this.editor.project;
    let root = project.rootFor(ticket);
    if (!root || root.singleFile) {
      status("语言服务需要打开项目目录");
      throw "command.cancelled";
    }
    if (!root.trusted) root = await project.trust(root);
    if (!root?.trusted) throw "command.cancelled";
    const language = data.language;
    if (
      (await ask(
        `在 ${root.name} 启动 ${data.server.name}？`,
        `${toolSummary(data)}\n\n将同步此文件的未保存内容。工具可读取项目、运行构建脚本并联网，会占用额外内存。仅在你信任此项目和工具时继续。`,
        ["启动并连接"],
      )) !== 0
    )
      throw "command.cancelled";
    this.check(tab);
    if (tab.language !== language || this.editor.current !== tab) throw "command.stale";
    if (this.starting.has(tab)) throw "service.busy";
    const ready = this.get(tab);
    if (ready) return ready;
    this.starting.add(tab);
    status(`正在连接 ${data.server.name}…`);
    let result: Lease;
    try {
      result = await lsp(ticket, { action: "start", language }, lease);
    } catch (e) {
      if (tab.language === language && project.rootFor(ticket)) this.record(tab, e);
      status(`${data.server.name} · ${describe(e)}，可从“语言工具”重试`);
      throw e;
    } finally {
      this.starting.delete(tab);
    }
    this.check(tab);
    if (
      tab.language !== language ||
      result.root !== ticket.root ||
      result.server !== data.server.name ||
      result.state !== "ready"
    )
      throw "command.stale";
    const link = { ticket, lease: result, language, version: -1, timer: 0 };
    if (!this.lanes.has(result.id)) this.lanes.set(result.id, new Lane());
    this.links.set(tab, link);
    status(
      `${result.server} · ${result.encoding} · ${result.capabilities.map((c) => capabilities[c]).join("、")}`,
    );
    this.editor.render();
    return link;
  }
  busy(tab: DocumentTab) {
    const link = this.get(tab);
    return !!link && !!this.lanes.get(link.lease.id)?.busy;
  }
  async use<T>(
    tab: DocumentTab,
    capability: Capability,
    run: (link: Link, version: number) => Promise<T>,
    saved = false,
  ) {
    const version = tab.model.version;
    const link = await this.connect(tab);
    if (!link.lease.capabilities.includes(capability)) {
      status(`${link.lease.server} 未提供${capabilities[capability]}`);
      throw "command.cancelled";
    }
    const lane = this.lanes.get(link.lease.id);
    if (!lane) throw "command.stale";
    return lane.push(async () => {
      const verify = () => {
        this.check(tab, link);
        if (tab.model.version !== version) throw "command.stale";
      };
      verify();
      try {
        if (link.version !== version || saved) {
          if (tab.model.doc.length > 4 * 1024 * 1024) throw "file.limit";
          const doc: Document = {
            path: tab.target.path,
            language: tab.language,
            documentVersion: version,
            text: tab.model.raw(),
            disk: tab.disk,
            format: tab.format,
            dirty: tab.dirty,
          };
          await lsp(
            link.ticket,
            { action: "sync", lease: link.lease, doc, saved: saved && !tab.dirty },
            yes,
          );
          link.version = version;
        }
        if (tab.model.version !== version || this.links.get(tab) !== link)
          throw "command.cancelled";
        const value = await run(link, version);
        if (tab.model.version !== version || this.links.get(tab) !== link)
          throw "command.cancelled";
        verify();
        return value;
      } catch (e) {
        if (this.get(tab) === link) this.record(tab, e);
        if (e === "command.stale" && this.links.get(tab) === link) {
          this.close(tab);
          this.editor.render();
        }
        if (e === "service.unavailable" || e === "service.timeout") {
          this.forget(link.lease.id);
          status(`${link.lease.server} · ${describe(e)}。请重新连接。`);
        }
        throw e;
      }
    });
  }
  private schedule(tab: DocumentTab, saved: boolean) {
    const link = this.get(tab);
    if (!link) return;
    for (const fn of this.invalidate) fn(tab);
    clearTimeout(link.timer);
    link.timer = window.setTimeout(
      () => {
        if (this.get(tab) !== link) return;
        if (tab.model.isComposing) {
          this.schedule(tab, false);
          return;
        }
        this.use(tab, "diagnostics", async () => {}, saved)
          .then(() => {
            for (const fn of this.updated) fn(tab);
          })
          .catch((e) => {
            if (e !== "command.stale") report(e);
          });
      },
      saved ? 30 : 300,
    );
  }
  private detach(tab: DocumentTab) {
    const link = this.get(tab);
    if (!link) return;
    clearTimeout(link.timer);
    this.links.delete(tab);
    for (const fn of this.invalidate) fn(tab);
    if (![...this.links.values()].some((v) => v.lease.id === link.lease.id))
      this.lanes.delete(link.lease.id);
  }
  forget(id: string) {
    for (const [tab, link] of this.links) if (link.lease.id === id) this.detach(tab);
    this.editor.render();
  }
  private close(tab: DocumentTab) {
    const link = this.get(tab);
    if (!link) return;
    const lane = this.lanes.get(link.lease.id);
    this.detach(tab);
    if (!this.editor.project.rootFor(link.ticket)) return;
    lane
      ?.push(() =>
        lsp(
          link.ticket,
          { action: "close", lease: link.lease, path: tab.target.path, version: tab.model.version },
          yes,
        ),
      )
      .catch((e) => {
        if (e !== "command.stale") report(e);
      });
  }
  async stop(link: Link) {
    if (
      (await ask(
        "停止语言服务？",
        `${link.lease.server} 将断开此根目录内共享它的文件。编辑内容会保留。`,
        ["停止"],
      )) !== 0
    )
      return;
    try {
      await lsp(link.ticket, { action: "stop", lease: link.lease }, yes);
    } finally {
      this.forget(link.lease.id);
    }
  }
}
