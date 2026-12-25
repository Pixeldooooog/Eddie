import { describe } from "../../../../contracts/commands/index.js";
import {
  adapters,
  allowed,
  type DebugReport,
  type DebugSession,
  debugPreview,
  type Frame,
  report,
  type Step,
  stepNames,
  tools,
} from "../../../../contracts/tools/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { ask, control, report as error, status } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { Breakpoints } from "./breakpoints.js";
import { approve, configure } from "./config.js";
import { Inspector } from "./inspect.js";

type Run = { session: DebugSession; root: Root; state?: DebugReport };
const done = (v: unknown): v is true => v === true;
const labels = {
  starting: "启动中",
  running: "运行中",
  stopped: "暂停",
  exited: "已结束",
  failed: "连接断开",
};
function ipc<T>(root: Root, query: object, guard: (v: unknown) => v is T) {
  return request("debug", { ticket: root.ticket, query }, guard);
}
export class Debugger {
  private readonly heading = node("strong", "truncate", "未调试");
  private readonly output = node("pre", "debug-output");
  private readonly toolbar = node("div", "bar debug-tools");
  private readonly points: Breakpoints;
  private readonly inspector: Inspector;
  private readonly page: HTMLElement;
  private active: Run | undefined;
  private starting = false;
  private pending = 0;
  private last = 0;
  constructor(
    readonly editor: Editor,
    readonly bottom: Sections,
  ) {
    this.page = bottom.add("debug", "调试");
    this.points = new Breakpoints(editor);
    this.inspector = new Inspector((f) => this.go(f));
    const main = node("div", "fill debug-panes");
    main.append(this.inspector.calls, this.inspector.locals, this.output);
    this.output.tabIndex = 0;
    this.output.setAttribute("aria-label", "调试输出");
    this.page.append(this.toolbar, main);
    const { shell } = editor.explorer;
    this.points.update = async (root, points) => {
      const active = this.active;
      if (active?.root.ticket.token === root.ticket.token) {
        const next = await this.run(active, { kind: "breakpoints", points }, report);
        await this.accept(active, next);
      }
    };
    shell.add({
      id: "debug.start",
      title: "启动或继续调试",
      key: "F5",
      group: "调试",
      run: () => (this.active ? this.move("continue") : this.start()),
    });
    shell.add({
      id: "debug.stop",
      title: "停止调试",
      group: "调试",
      key: "⇧F5",
      run: () => this.stop(),
    });
    for (const [step, key] of [
      ["pause", "F8"],
      ["next", "F10"],
      ["into", "F11"],
      ["out", "⇧F11"],
    ] as const) {
      shell.add({
        id: `debug.${step}`,
        title: stepNames[step],
        key,
        group: "调试",
        enabled: () => !!this.active?.state && allowed(step, this.active.state.state),
        run: () => this.move(step),
      });
    }
    editor.project.before(async () => {
      if (!this.active && this.starting) throw "service.busy";
      if (!this.active) return true;
      return (
        (await ask("调试仍在运行", `${this.active.root.name} · 继续将停止程序。`, [
          "结束调试并继续",
        ])) === 0
      );
    });
    editor.project.watch((_, prev) => {
      if (prev.generation !== editor.project.generation) {
        this.active = undefined;
        this.inspector.clear();
        this.output.textContent = "";
        this.paint();
      }
    });
    const timer = window.setInterval(() => {
      const a = this.active;
      if (a?.state && !this.pending && !this.starting) void this.poll(a);
    }, 220);
    window.addEventListener("pagehide", () => window.clearInterval(timer), { once: true });
    this.paint();
  }
  private async go(f: Frame) {
    const run = this.active;
    if (!run || !f.path) return;
    await this.editor.open({
      root: run.root,
      path: f.path,
      line: f.line - 1,
      column: f.column - 1,
      pin: true,
      focus: true,
      origin: "debug",
    });
  }
  private check(a: Run) {
    if (a !== this.active) throw "command.stale";
    this.editor.project.check(a.root.ticket);
  }
  private async run<T>(a: Run, command: object, guard: (v: unknown) => v is T) {
    this.check(a);
    this.pending++;
    try {
      const result = await ipc(a.root, { action: "run", session: a.session, command }, guard);
      this.check(a);
      return result;
    } finally {
      this.pending--;
    }
  }
  private async poll(a: Run) {
    try {
      await this.accept(a, await this.run(a, { kind: "poll" }, report));
    } catch (e) {
      if (e === "service.busy" || a !== this.active) return;
      if (e === "debug.exited" || e === "command.stale" || e === "workspace.expired") {
        this.active = undefined;
        this.inspector.clear();
        this.paint("调试器断开");
        void ipc(a.root, { action: "stop", session: a.session }, done).catch(() => {});
      }
      error(e);
    }
  }
  private async start() {
    if (this.starting || this.active) throw "service.busy";
    const { project, current } = this.editor;
    const root = project.root;
    if (!root?.trusted || root.singleFile) throw "workspace.untrusted";
    this.starting = true;
    let prepared: Run | undefined;
    try {
      const found = await ipc(root, { action: "discover" }, tools);
      project.check(root.ticket);
      const config = await configure(
        root,
        found,
        this.points.list(root),
        current?.target.root.ticket.token === root.ticket.token ? current.target.path : undefined,
      );
      project.check(root.ticket);
      const plan = await ipc(root, { action: "preview", config }, debugPreview);
      prepared = { session: plan.session, root };
      if (!(await approve(plan))) return;
      project.check(root.ticket);
      const active = prepared;
      this.active = active;
      this.bottom.select("debug");
      this.last = 0;
      this.inspector.clear();
      this.output.textContent = "";
      this.paint();
      const state = await ipc(root, { action: "start", session: plan.session, config }, report);
      this.check(active);
      this.points.set(root, config.breakpoints);
      prepared = undefined;
      await this.accept(active, state);
    } catch (e) {
      if (prepared && this.active === prepared) {
        this.active = undefined;
        this.paint(describe(e));
      }
      throw e;
    } finally {
      this.starting = false;
      if (prepared)
        await ipc(root, { action: "stop", session: prepared.session }, done).catch(() => {});
    }
  }
  private async move(step: Step) {
    const a = this.active;
    if (!a?.state || !allowed(step, a.state.state)) throw "command.stale";
    await this.accept(a, await this.run(a, { kind: "move", step, stop: a.state.stop }, report));
  }
  private async stop() {
    const a = this.active;
    if (!a) return;
    await ipc(a.root, { action: "stop", session: a.session }, done);
    if (this.active === a) {
      this.active = undefined;
      this.inspector.clear();
      this.paint("已停止");
    }
  }
  private async accept(a: Run, next: DebugReport) {
    this.check(a);
    if (next.output || next.clipped) {
      this.output.textContent = (
        (this.output.textContent ?? "") +
        (next.clipped ? "\n[已截断]\n" : "") +
        next.output
      ).slice(-65536);
      this.output.scrollTop = this.output.scrollHeight;
    }
    const changed =
      a.state?.state !== next.state ||
      a.state.stop !== next.stop ||
      JSON.stringify(a.state.breakpoints) !== JSON.stringify(next.breakpoints);
    a.state = next;
    if (next.state === "exited" || next.state === "failed") {
      this.active = undefined;
      this.inspector.clear();
      this.paint(`${labels[next.state]} ${next.reason}`);
      void ipc(a.root, { action: "stop", session: a.session }, done).catch(() => {});
      return;
    }
    if (changed) this.paint();
    if (next.state !== "stopped") {
      if (changed) this.inspector.clear();
      return;
    }
    if (this.last === next.stop) return;
    this.last = next.stop;
    this.bottom.select("debug");
    try {
      await this.inspector.show((query, guard) =>
        this.run(a, { kind: "inspect", stop: next.stop, query }, guard),
      );
    } catch (e) {
      if (e === "service.busy") this.last = 0;
      else error(e);
    }
  }
  private paint(message = "未调试") {
    const a = this.active;
    const data = a?.state;
    const count = data?.breakpoints.filter((p) => p.verified).length ?? 0;
    this.heading.textContent = a
      ? `${adapters[a.session.adapter]} · ${labels[data?.state ?? "starting"]} ${data?.reason ?? ""}`
      : message;
    this.heading.title = a?.root.name ?? message;
    this.toolbar.replaceChildren(this.heading);
    if (!a) {
      const button = control("启动调试", () => this.start(), "play");
      button.dataset.focus = "";
      this.toolbar.append(button, node("span", "muted truncate", "F9 断点 · ⌥F9 条件断点"));
      return;
    }
    if (data) {
      const details = control(`断点 ${count}/${data.breakpoints.length}`, () => {
        if (!data.breakpoints.length) return status("按 F9 设置断点");
        return ask(
          "适配器断点",
          data.breakpoints
            .map((b) => `${b.path}:${b.line} · ${b.verified ? `命中位置 ${b.actual}` : "未验证"}`)
            .join("\n"),
          [],
        );
      });
      this.toolbar.append(details);
      for (const step of Object.keys(stepNames) as Step[])
        if (allowed(step, data.state))
          this.toolbar.append(control(stepNames[step], () => this.move(step)));
    }
    this.toolbar.append(control("停止", () => this.stop(), "stop", false, "push"));
  }
}
