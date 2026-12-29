import {
  type Capabilities,
  capabilities,
  type Launch,
  type Panel,
  panel,
  providers,
} from "../../../../contracts/panels/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { deliver, type Endpoint } from "../context/delivery.js";
import type { Context } from "../context/index.js";
import { element, node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { ask, control, report, status } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import type { ConsoleView } from "../terminal/index.js";
import { type Agent, confirmLaunch, launcher } from "./start.js";

export interface Session {
  panel: Panel;
  root: Root;
  view: ConsoleView;
  node: HTMLElement;
  label: string;
  code?: number | null;
  end: HTMLElement;
}

export class Agents {
  readonly sessions: Session[] = [];
  readonly beforeStart = new Set<
    (root: Root) => Promise<undefined | ((session?: Session) => void)>
  >();
  readonly onStart = new Set<(s: Session) => void>();
  readonly onEnd = new Set<(s: Session) => void>();
  readonly onClose = new Set<(s: Session) => void>();
  readonly tools = new Set<(s: Session) => HTMLButtonElement[]>();
  private available: Capabilities[] = [];
  private wrap = node("div", "agent-stack vstack fill");
  private bar = node("div", "bar agent-controls");
  private body = node("div", "agent-content fill");
  private tracks = node("div", "hstack agent-list");
  private tabs = element("assistant-tabs");
  private atBottom = false;
  private dock: HTMLElement;
  private starting = false;
  private split = false;
  private last = new Map<string, Session>();
  active: Session | undefined;
  get shell() {
    return this.editor.explorer.shell;
  }
  get project() {
    return this.editor.project;
  }
  constructor(
    readonly editor: Editor,
    readonly context: Context,
    private bottom: Sections,
  ) {
    this.dock = bottom.add("agents", "助手");
    this.wrap.append(this.bar, this.body);
    element("panels").append(this.wrap);
    this.dock.append(control("将右侧助手移到底部", () => this.move(true), "bottom"));
    this.tabs.replaceChildren(
      node("strong", "", "编程助手"),
      control("移到底部", () => this.move(true), "bottom", true, "push"),
      control("新建面板", () => this.menu(), "add", true),
    );
    context.target = () => this.endpoint(this.active);
    context.focus = () => this.focus();
    for (const agent of ["claude", "codex", "custom"] as const) {
      this.shell.add({
        id: `assistant.start.${agent}`,
        title: `新建 ${providers[agent]} 面板`,
        group: "助手",
        run: () => this.start(agent, false),
      });
      if (agent !== "custom")
        this.shell.add({
          id: `assistant.resume.${agent}`,
          title: `继续 ${providers[agent]} 最近会话`,
          group: "助手",
          run: () => this.start(agent, true),
        });
    }
    this.shell.add({
      id: "assistant.choose",
      title: "选择插入目标面板",
      group: "助手",
      key: "⌃⌘L",
      run: () => this.menu(),
    });
    this.shell.add({
      id: "assistant.reader",
      title: "切换当前助手读屏支持",
      group: "助手",
      keywords: "VoiceOver",
      enabled: () => !!this.active,
      run: () => {
        const session = this.active;
        if (!session) return;
        this.focus(session);
        session.view.toggleReader();
      },
    });
    this.shell.add({
      id: "assistant.stop",
      title: "停止当前助手",
      group: "助手",
      enabled: () => !!this.active?.view.running,
      run: () => this.active && this.stop(this.active),
    });
    this.tools.add((s) => [
      control("手动", async () => {
        const n = await ask(
          "仅手动插入 · 未共享选区",
          `${s.label}\n当前版本未启用自动联动。可选中代码按 ⌘L 加入引用或按 ⌥⌘L 加入正文。内容会进入该 CLI，提交后可能发送给模型。`,
          ["加入选区引用", "插入选中正文"],
        );
        if (n < 0) return;
        if (this.active !== s) throw "command.stale";
        await this.context.selection(n === 1);
      }),
    ]);
    this.project.before(async (kind) => {
      if (this.starting) throw "service.busy";
      const active = this.sessions.filter((s) => s.view.running);
      if (!active.length) return true;
      const another = kind === "choose" || kind === "reopen";
      const choice = await ask(
        `${active.length} 个助手仍在运行`,
        `${active.map((s) => s.label).join("\n")}\n继续关闭会停止这些进程。`,
        another ? ["另开窗口保留会话", "停止并继续"] : ["停止并继续"],
      );
      if (another && choice === 0) this.shell.run("file.newWindow");
      return choice === (another ? 1 : 0);
    });
    this.project.watch((kind, prev) => {
      if (this.project.generation !== prev.generation) {
        for (const s of [...this.sessions]) this.dispose(s);
        this.last.clear();
        this.active = undefined;
        this.refresh().catch(report);
      }
      if (kind === "active") this.active = this.last.get(this.project.root?.ticket.token ?? "");
      this.paint();
    });
    this.editor.prefs.watch(() => {
      for (const s of this.sessions) s.view.size(this.font());
    });
    this.paint();
    this.refresh().catch(report);
  }
  private font() {
    return Number(this.editor.prefs.value("terminal.fontSize") ?? 13);
  }
  private async refresh() {
    const gen = this.project.generation;
    const data = await request("providers", undefined, capabilities);
    if (this.project.generation === gen) {
      this.available = data;
      this.paint();
    }
  }
  private move(bottom: boolean) {
    this.atBottom = bottom;
    (bottom ? this.dock : element("panels")).append(this.wrap);
    element("panels").replaceChildren(
      ...(bottom
        ? [control("助手位于底部 · 移回右侧", () => this.move(false), "assistant")]
        : [this.wrap]),
    );
    this.dock.replaceChildren(
      ...(bottom ? [this.wrap] : [control("将右侧助手移到底部", () => this.move(true), "bottom")]),
    );
    this.wrap.classList.toggle("horizontal", bottom);
    if (bottom && this.shell.visible("assistant")) this.shell.toggle("assistant");
    this.focus();
    this.paint();
  }
  private reveal() {
    if (this.atBottom) this.bottom.select("agents");
    else {
      element("panels").dispatchEvent(new Event("show-agents"));
      this.shell.focus("assistant");
    }
  }
  focus(s = this.active) {
    if (s && !this.sessions.includes(s)) throw "command.stale";
    this.reveal();
    if (s) this.select(s);
    if (s) s.view.focus();
    else this.wrap.querySelector("button")?.focus();
  }
  private select(s: Session) {
    this.project.check(s.panel.ticket);
    this.last.set(s.panel.ticket.token, s);
    if (this.active === s) return;
    this.active = s;
    const root = this.project.rootFor(s.panel.ticket);
    if (root) this.project.select(root);
    this.paint();
  }
  endpoint(s?: Session): Endpoint | undefined {
    if (!s?.view.running) return;
    return {
      panel: s.panel,
      label: s.label,
      view: s.view,
      focus: () => this.focus(s),
      selected: () => this.active === s && s.view.running === s.panel,
    };
  }
  menu() {
    picker("助手面板", [
      ...this.sessions.map((s) => ({
        title: s.label,
        hint: s.view.running ? "运行中" : "已停止",
        choose: () => this.focus(s),
      })),
      ...this.available.flatMap((c) => {
        const p = c.provider;
        if (p === "shell") return [];
        const rows = [
          {
            title: `新建 ${providers[p]}`,
            hint: c.available ? c.mode : "选择可执行文件…",
            choose: () => this.start(p, false, !c.available),
          },
        ];
        if (c.resume) {
          rows.push({
            title: `继续 ${providers[p]}`,
            hint: "最近会话",
            choose: () => this.start(p, true, !c.available),
          });
          if (c.available)
            rows.push({
              title: `手动选择 ${providers[p]} 路径…`,
              hint: "只用于此次启动",
              choose: () => this.start(p, false, true),
            });
        }
        return rows;
      }),
      { title: this.atBottom ? "移到右侧" : "移到底部", choose: () => this.move(!this.atBottom) },
      { title: "重新检查本机安装", choose: () => this.refresh() },
    ]);
  }
  async start(provider: Agent, resume: boolean, choose = false) {
    if (this.starting || this.sessions.length >= 12) throw "service.busy";
    let root = this.project.root;
    if (!root || root.singleFile) {
      this.focus();
      status("请先打开项目文件夹");
      return;
    }
    if (!root.trusted) root = await this.project.trust(root);
    if (!root?.trusted) return;
    this.starting = true;
    const host = node("div", "agent-session vstack");
    let view: ConsoleView | undefined;
    let created: Panel | undefined;
    const captured: Array<(session?: Session) => void> = [];
    try {
      if (!this.available.length) await this.refresh();
      const capability = this.available.find((c) => c.provider === provider);
      if (!capability) throw "service.unavailable";
      const manual = choose || !capability.available;
      if (!(await confirmLaunch(provider, root.name, resume, capability.mode, manual))) return;
      this.project.check(root.ticket);
      for (const fn of this.beforeStart) {
        const done = await fn(root);
        if (done) captured.push(done);
      }
      this.reveal();
      const { ConsoleView } = await import("../terminal/index.js");
      const mount = node("div", "fill");
      const end = node("div", "agent-state hstack");
      host.append(end, mount);
      this.body.append(host);
      let session: Session | undefined;
      view = new ConsoleView(
        mount,
        {
          paste: (_, text) => {
            const to = this.endpoint(session);
            if (to) return deliver(to, { source: "clipboard", text, references: [] });
          },
          end: (_, code) => {
            if (!session) return;
            session.code = code;
            for (const fn of this.onEnd) fn(session);
            this.paint();
          },
        },
        this.font(),
      );
      const config: Launch = {
        provider,
        resume,
        custom: null,
        ticket: root.ticket,
        cwd: "",
        cols: view.term.cols,
        rows: view.term.rows,
      };
      const started = await request("launch", { config, choose: manual }, panel);
      created = started;
      this.project.check(started.ticket);
      if (root.ticket.token !== started.ticket.token || started.provider !== provider)
        throw "command.invalid";
      session = {
        panel: started,
        view,
        node: host,
        label: `${providers[provider]} · ${root.name} #${started.serial}`,
        root,
        end,
      };
      const local = session;
      host.addEventListener("focusin", () => this.select(local));
      host.onpointerdown = () => this.select(local);
      this.context.drop(host, () => this.endpoint(local));
      this.sessions.push(session);
      for (const done of captured.splice(0)) done(session);
      view.attach(started);
      this.select(session);
      this.focus(session);
      for (const fn of this.onStart) fn(session);
      status("仅手动插入 · 请在 CLI 中核对后回车");
    } catch (e) {
      if (created)
        await request(
          "panel",
          { action: "stop", panel: created },
          (v): v is true => v === true,
        ).catch(() => {});
      const partial = this.sessions.find((s) => s.node === host);
      if (partial) this.dispose(partial);
      else {
        view?.dispose();
        host.remove();
      }
      this.paint();
      throw e;
    } finally {
      for (const done of captured) done();
      this.starting = false;
    }
  }
  private async stop(s: Session) {
    if (!s.view.running) return true;
    if ((await ask("停止助手？", `${s.label}\n未完成的请求不会自动重放。`, ["停止"])) !== 0)
      return false;
    await s.view.stop();
    return true;
  }
  private dispose(s: Session) {
    const i = this.sessions.indexOf(s);
    if (i < 0) return;
    this.sessions.splice(i, 1);
    s.view.dispose();
    s.node.remove();
    for (const fn of this.onClose) fn(s);
    const key = s.panel.ticket.token;
    if (this.last.get(key) === s) this.last.delete(key);
    if (this.active === s) this.active = undefined;
  }
  private async close(s: Session) {
    if (!(await this.stop(s))) return;
    this.dispose(s);
    const remaining = this.sessions.findLast((v) => v.panel.ticket.token === s.panel.ticket.token);
    if (!this.active && remaining) this.select(remaining);
    this.paint();
  }
  paint() {
    const active = this.active;
    const key = this.project.root?.ticket.token;
    const other = this.split
      ? this.sessions.findLast((s) => s !== active && s.panel.ticket.token === key)
      : undefined;
    this.body.classList.toggle("paired", !!other && !!active);
    this.body.querySelector(".agent-launch")?.remove();
    this.tracks.replaceChildren();
    for (const s of this.sessions) {
      const button = control(s.label, () => this.focus(s));
      button.setAttribute("aria-pressed", String(s === active));
      this.tracks.append(button);
      s.node.hidden = s !== active && s !== other;
      s.node.classList.toggle("target", s === active);
      const label = node(
        "span",
        "truncate",
        s.view.running
          ? `${s === active ? "插入到 " : ""}${s.label}`
          : `已退出 · ${s.code ?? "停止或断开"}`,
      );
      label.title = s.label;
      s.end.replaceChildren(label);
      if (s === active && s.view.running) {
        for (const fn of this.tools) s.end.append(...fn(s));
        s.end.append(control("停止", () => this.stop(s), "stop", true, "push"));
      } else if (!s.view.running && s.panel.provider !== "shell") {
        const agent = s.panel.provider;
        s.end.append(control("重新启动", () => this.start(agent, false)));
        if (agent !== "custom") s.end.append(control("继续", () => this.start(agent, true)));
      }
      s.end.append(control("关闭面板", () => this.close(s), "close", true));
    }
    if (!active)
      this.body.append(
        launcher(
          this.project,
          this.available,
          (...args) => this.start(...args),
          () => this.refresh(),
        ),
      );
    this.bar.replaceChildren(this.tracks);
    this.bar.hidden = !this.atBottom && !this.sessions.length;
    if (active)
      this.bar.append(
        control(
          this.split ? "合并面板" : "并排显示两个面板",
          () => {
            this.split = !this.split;
            this.paint();
          },
          "split",
          true,
        ),
      );
    this.bar.append(control("选择助手或切换面板", () => this.menu(), "more", true));
    if (this.atBottom)
      this.bar.append(control("移到右侧", () => this.move(false), "assistant", true));
    this.tracks
      .querySelector("[aria-pressed=true]")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}
