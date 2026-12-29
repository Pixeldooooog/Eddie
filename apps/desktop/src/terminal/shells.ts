import { number, string } from "../../../../contracts/files/index.js";
import type { Launch, Panel } from "../../../../contracts/panels/index.js";
import { shell } from "../../../../contracts/tools/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { deliver } from "../context/delivery.js";
import { node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import type { FileActions } from "../explorer/actions.js";
import { parentPath } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { ask, control, query, status } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";
import { TerminalDock } from "./dock.js";
import type { ConsoleView } from "./index.js";
import { links } from "./links.js";

interface Info {
  pid: number;
  cwd: string | null;
  jobs: number;
}
function valid(v: unknown): v is Info {
  return (
    object(v) && number(v.pid) && v.pid > 1 && number(v.jobs) && (v.cwd === null || string(v.cwd))
  );
}
export interface Session {
  root: Root;
  panel: Panel;
  view: ConsoleView;
  button: HTMLButtonElement;
  source: ReturnType<typeof links>;
  info?: Info;
  code?: number | null;
}
const label = (s: Session) => `${s.root.name} · zsh #${s.panel.serial}`;
const owner = (s: Session) => {
  if (!s.view.running) return `已结束 · ${s.code ?? "停止"}`;
  if (!s.info) return "进程状态待确认";
  const cwd = s.info.cwd === null ? "当前目录在项目外或不可用" : s.info.cwd || ".";
  return `${cwd} · PID ${s.info.pid} · ${s.info.jobs} 个子进程`;
};
export class Shells {
  readonly sessions: Session[] = [];
  active: Session | undefined;
  send: ((s: Session) => unknown) | undefined;
  private readonly dock: TerminalDock;
  private readonly page: HTMLElement;
  private readonly tabs = node("div", "hstack shell-tabs");
  private readonly body = node("div", "fill");
  private readonly info = node("span", "muted truncate");
  private readonly blank = node("div", "shell-blank");
  private starting = false;
  private inspecting = false;
  constructor(
    readonly editor: Editor,
    actions: FileActions,
    readonly bottom: Sections,
  ) {
    const { project, explorer } = editor;
    this.dock = new TerminalDock(editor, bottom, () => this.active?.view.focus());
    this.page = this.dock.page;
    const create = () => this.start(project.root, "");
    const more = async () => {
      const root = project.root;
      const cwd = await query(
        "在指定目录新建终端",
        this.active?.root === root ? (this.active?.info?.cwd ?? "") : "",
        "当前根内的相对目录。原终端和任务继续保留。",
      );
      return this.start(root, cwd);
    };
    const bar = node("div", "bar");
    const add = control("新建终端", create, "add", true);
    add.dataset.focus = "";
    bar.append(
      this.tabs,
      add,
      control("指定启动目录", more, "folder", true),
      control("从可见输出打开源码", () => this.active?.source.visible(), "target", true),
      control("插入选中输出到助手", () => this.active && this.send?.(this.active), "send", true),
      control("关闭当前终端", () => this.close(), "close", true),
    );
    this.blank.append(
      control("打开独立 zsh 终端", create, "terminal"),
      node("span", "muted", "仅在受信任项目中启动。输入 cd 可切换目录。"),
    );
    this.body.append(this.blank);
    const footer = node("div", "shell-footer hstack");
    footer.append(this.info);
    this.page.append(bar, this.body, footer);
    actions.extra.add((row) =>
      row.root.trusted && !row.root.singleFile
        ? [
            {
              title: "在此目录新建终端",
              choose: () =>
                this.start(
                  row.root,
                  row.entry.kind === "directory" ? row.path : parentPath(row.path),
                ),
            },
          ]
        : [],
    );
    explorer.shell.add({
      id: "terminal.focus",
      title: "打开或聚焦终端",
      key: "⌃`",
      group: "终端",
      run: () => (this.active ? this.select(this.active) : create()),
    });
    explorer.shell.add({ id: "terminal.new", title: "新建终端", group: "终端", run: create });
    explorer.shell.add({
      id: "terminal.reader",
      title: "切换当前终端读屏支持",
      group: "终端",
      keywords: "VoiceOver",
      enabled: () => !!this.active,
      run: () => {
        const session = this.active;
        if (!session) return;
        this.select(session);
        session.view.toggleReader();
      },
    });
    explorer.shell.add({
      id: "terminal.directory",
      title: "在指定目录新建终端",
      group: "终端",
      run: more,
    });
    explorer.shell.add({
      id: "terminal.links",
      title: "从终端可见输出打开文件",
      group: "终端",
      run: () => this.active?.source.visible(),
    });
    project.before(async () => {
      if (this.starting) throw "service.busy";
      return this.confirm(this.sessions.filter((s) => s.view.running));
    });
    project.watch((_, old) => {
      if (project.generation !== old.generation) {
        for (const s of [...this.sessions]) this.dispose(s);
        this.paint();
      }
    });
    editor.prefs.watch(() => {
      for (const s of this.sessions) s.view.size(this.size());
    });
    const timer = window.setInterval(() => {
      const s = this.active;
      if (
        !s?.view.running ||
        this.inspecting ||
        !this.page.getClientRects().length ||
        document.hidden
      )
        return;
      this.inspecting = true;
      void this.refresh(s).finally(() => {
        this.inspecting = false;
      });
    }, 1800);
    window.addEventListener("pagehide", () => window.clearInterval(timer), { once: true });
  }
  private size() {
    return Number(this.editor.prefs.value("terminal.fontSize") ?? 13);
  }
  private async refresh(s: Session) {
    try {
      const info = await request("panel", { action: "info", panel: s.panel }, valid);
      if (s.view.running) s.info = info;
    } catch {
      delete s.info;
    }
    if (s === this.active) this.describe(s);
  }
  private describe(s: Session) {
    this.info.textContent = `${label(s)} · ${owner(s)}`;
    this.info.title = this.info.textContent;
  }
  private paint() {
    this.blank.hidden = !!this.active;
    this.info.textContent = "";
    for (const s of this.sessions) {
      s.button.setAttribute("aria-pressed", String(this.active === s));
      s.button.textContent = label(s) + (s.view.running ? "" : " · 已结束");
      s.view.node.hidden = s !== this.active;
      if (s === this.active) this.describe(s);
    }
  }
  private async confirm(items: Session[]) {
    if (!items.length) return true;
    await Promise.all(items.map((s) => this.refresh(s)));
    const detail = items.map((s) => `${label(s)} · ${owner(s)}`).join("\n");
    return (
      (await ask(
        "停止这些终端？",
        `${detail}\n未完成的任务可能会中断，已自行脱离会话的进程不受控制。`,
        ["停止并关闭"],
      )) === 0
    );
  }
  private async close() {
    const s = this.active;
    if (!s || (s.view.running && !(await this.confirm([s])))) return;
    await s.view.stop();
    this.dispose(s);
    this.paint();
    this.active?.view.focus();
  }
  private dispose(s: Session) {
    const i = this.sessions.indexOf(s);
    if (i < 0) return;
    this.sessions.splice(i, 1);
    s.source.dispose();
    s.view.dispose();
    s.button.remove();
    if (s === this.active) this.active = this.sessions.at(-1);
  }
  select(s: Session) {
    if (!this.sessions.includes(s)) throw "command.stale";
    this.active = s;
    this.editor.project.select(s.root);
    this.paint();
    this.dock.show();
    s.button.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (s.view.running) void this.refresh(s);
  }
  private async start(root: Root | undefined, cwd: string) {
    if (!root?.trusted || root.singleFile) throw "workspace.untrusted";
    const { project } = this.editor;
    project.check(root.ticket);
    if (this.starting || project.busy) throw "service.busy";
    if (this.sessions.length >= 12) throw "file.limit";
    this.starting = true;
    let view: ConsoleView | undefined;
    let panel: Panel | undefined;
    let session: Session | undefined;
    try {
      this.dock.show();
      const { ConsoleView } = await import("./index.js");
      view = new ConsoleView(
        this.body,
        {
          paste: (_, text) => {
            const s = session;
            if (!s || s !== this.active) throw "command.stale";
            return deliver(
              {
                panel: s.panel,
                label: label(s),
                view: s.view,
                selected: () => s === this.active && this.dock.visible,
                focus: () => s.view.focus(),
              },
              { text, references: [], source: "clipboard" },
            );
          },
          end: (_, code) => {
            if (session) session.code = code;
            this.paint();
          },
        },
        this.size(),
      );
      const config: Launch = {
        ticket: root.ticket,
        cwd,
        provider: "shell",
        resume: false,
        custom: null,
        cols: view.term.cols,
        rows: view.term.rows,
      };
      panel = await request("shell", config, shell);
      project.check(panel.ticket);
      if (panel.ticket.token !== root.ticket.token || panel.cwd !== cwd) throw "command.stale";
      const button = control("终端", () => session && this.select(session));
      button.title = `${root.name}/${cwd} · zsh -f`;
      const source = links(
        view.term,
        panel,
        root,
        this.editor,
        () => !!session && this.sessions.includes(session),
        () => status("按 ⌃` 返回终端"),
      );
      session = { root, panel, button, view, source };
      this.sessions.push(session);
      this.tabs.append(button);
      view.attach(panel);
      this.select(session);
    } catch (e) {
      if (panel)
        await request("panel", { action: "stop", panel }, (v): v is true => v === true).catch(
          () => {},
        );
      if (session) this.dispose(session);
      else view?.dispose();
      this.paint();
      throw e;
    } finally {
      this.starting = false;
    }
  }
}
