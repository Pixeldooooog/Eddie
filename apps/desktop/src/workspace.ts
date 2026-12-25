import {
  active,
  object,
  type Root,
  type Ticket,
  type Workspace,
  workspace,
} from "../../../contracts/workspace/index.js";
import { request } from "./ipc.js";
import { ask, report, status } from "./shell/controls.js";
export interface Recent {
  id: string;
  names: string[];
}
export function recent() {
  return request(
    "recent",
    undefined,
    (raw): raw is Recent[] =>
      Array.isArray(raw) &&
      raw.length <= 20 &&
      raw.every(
        (r) =>
          object(r) &&
          typeof r.id === "string" &&
          Array.isArray(r.names) &&
          r.names.every((n) => typeof n === "string"),
      ),
  );
}
export type Transition = "choose" | "close" | "reopen" | "trust" | "active" | "exit";
type Observer = (kind: Transition, previous: Workspace) => unknown;
type Before = (kind: Transition) => Promise<boolean>;
export class Project {
  readonly discard: { lease: string; version: number }[] = [];
  readonly onCancel = new Set<() => void>();
  cancel() {
    for (const fn of this.onCancel) fn();
  }
  get busy() {
    return this.switching;
  }
  private listeners = new Set<Observer>();
  private checks = new Set<Before>();
  private switching = false;
  private selected = "";
  constructor(public state: Workspace) {}
  get root() {
    return this.state.roots.find((r) => r.ticket.root === this.selected) ?? this.state.roots[0];
  }
  get generation() {
    return this.state.generation;
  }
  rootFor(ticket: Ticket) {
    return this.state.roots.find(
      (r) => r.ticket.token === ticket.token && active(this.state, ticket),
    );
  }
  select(root: Root) {
    if (root === this.root || !active(this.state, root.ticket)) return;
    this.selected = root.ticket.root;
    this.notify("active", this.state);
  }
  check(ticket: Ticket) {
    if (!active(this.state, ticket)) throw "workspace.expired";
  }
  watch(fn: Observer) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }
  before(fn: Before) {
    this.checks.add(fn);
    return () => this.checks.delete(fn);
  }
  async allow(kind: Transition) {
    for (const check of this.checks) if (!(await check(kind))) return false;
    return true;
  }
  private notify(kind: Transition, prev: Workspace) {
    for (const listener of this.listeners) {
      try {
        Promise.resolve(listener(kind, prev)).catch(report);
      } catch (e) {
        report(e);
      }
    }
  }
  async change(kind: Exclude<Transition, "active" | "exit">, args: Record<string, unknown> = {}) {
    if (this.switching) throw "service.busy";
    this.switching = true;
    const previous = this.state;
    try {
      if ((kind !== "trust" || !args.enabled) && !(await this.allow(kind))) return;
      const prev = this.state;
      const body = kind === "trust" ? args : { ...args, generation: prev.generation };
      const next = await request(kind, { ...body, discard: this.discard }, workspace);
      if (next.window !== prev.window || this.state !== prev || next.generation < prev.generation)
        throw "workspace.expired";
      this.state = next;
      if (kind !== "trust" && !args.append) this.selected = "";
      status(next.roots.length ? "" : "工作区已关闭");
      this.notify(kind, prev);
    } finally {
      this.discard.length = 0;
      this.switching = false;
      if (previous === this.state) this.cancel();
    }
  }
  async trust(target?: Root) {
    let root = target;
    if (!root && this.state.roots.length > 1) {
      const index = await ask(
        "管理项目信任",
        "选择要修改的根目录",
        this.state.roots.map((r, i) => `${i + 1} · ${r.name}${r.trusted ? " ✓" : ""}`),
      );
      if (index < 0) return;
      root = this.state.roots[index];
    }
    root ??= this.root;
    if (!root) throw "file.missing";
    const yes = await ask(
      root.trusted ? "恢复只读？" : `信任 ${root.name}？`,
      root.trusted
        ? "将撤销写入和新进程权限。"
        : root.singleFile
          ? "仅允许编辑选中的单个文件。"
          : "信任后可保存文件、读取项目设置，并按需启动本地工具。工具可能执行项目代码。只信任来源可靠的项目，重开后恢复只读。",
      [root.trusted ? "恢复只读" : "信任并允许编辑"],
    );
    if (yes !== 0) return;
    await this.change("trust", { ticket: root.ticket, enabled: !root.trusted });
    return this.rootFor(root.ticket);
  }
}
