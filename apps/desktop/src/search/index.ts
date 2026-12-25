import { describe } from "../../../../contracts/commands/index.js";
import { batch } from "../../../../contracts/files/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { FileActions } from "../explorer/actions.js";
import type { Explorer } from "../explorer/index.js";
import { request } from "../ipc.js";
import { act, control, field } from "../shell/controls.js";
import { SearchEpoch } from "./epoch.js";
import { parseName, Results } from "./results.js";

const ok = (v: unknown): v is true => v === true;
export class Search {
  readonly input = field("查找", "搜索内容");
  readonly path = field("限制路径", "子目录，例如 src/api");
  readonly pattern = control(".*", () => this.flip(this.pattern));
  readonly sensitive = control("Aa", () => this.flip(this.sensitive));
  readonly ignored = control("含忽略项", () => this.flip(this.ignored));
  readonly hidden = control("含隐藏项", () => this.flip(this.hidden));
  readonly mode = control("文件名", () => this.show(!this.fileMode));
  readonly meta = node("div", "search-meta");
  readonly tools = node("div", "search-controls");
  readonly results: Results;
  private epoch = new SearchEpoch();
  private timer: number | undefined;
  private limit = 500;
  private pending: { root: Root; id: string } | undefined;
  completed: { root: Root; query: object } | undefined;
  readonly modeChanged = new Set<(files: boolean) => void>();
  fileMode = false;
  buffers: (root: Root) => Record<string, string> = () => ({});
  constructor(
    readonly explorer: Explorer,
    actions: FileActions,
  ) {
    const { project, shell, sections } = explorer;
    const page = sections.add("search", "搜索");
    this.results = new Results((target) => explorer.open(target));
    this.input.dataset.focus = "";
    this.input.oninput = (e) => {
      if (!(e instanceof InputEvent && e.isComposing)) this.schedule();
    };
    this.input.addEventListener("compositionend", () => this.schedule());
    this.path.oninput = () => this.schedule();
    this.input.onkeydown = (e) => {
      if (e.key === "Escape") {
        this.cancel();
        this.meta.textContent = "已停止";
        return;
      }
      if (!this.results.items.length && e.key === "Enter") {
        this.schedule(0);
        return;
      }
      this.results.key(e);
    };
    this.path.onkeydown = (e) => {
      if (e.key === "Enter") this.schedule(0);
    };
    this.mode.title = "切换文件名与内容搜索";
    this.pattern.title = "使用正则表达式";
    this.sensitive.title = "区分大小写";
    for (const b of [this.pattern, this.hidden, this.sensitive, this.ignored])
      b.setAttribute("aria-pressed", "false");
    const row = node("div", "hstack");
    row.append(
      this.input,
      control(
        "取消搜索",
        () => {
          this.cancel();
          this.meta.textContent = "已停止";
        },
        "stop",
        true,
      ),
    );
    const options = node("div", "hstack");
    options.append(this.mode, this.pattern, this.sensitive, this.ignored, this.hidden);
    this.tools.append(row, options, this.path);
    this.meta.role = "status";
    page.append(this.tools, this.meta, this.results.view);
    shell.add({
      id: "search.files",
      title: "按路径或行号打开文件",
      keywords: "quick open",
      group: "文件",
      key: "⌘P",
      run: () => this.show(true),
    });
    shell.add({
      id: "search.text",
      title: "在项目中搜索",
      keywords: "查找 全文 正则",
      group: "文件",
      key: "⇧⌘F",
      run: () => this.show(false),
    });
    actions.extra.add((row) =>
      row.entry.kind === "directory"
        ? [
            {
              title: "在此目录搜索",
              choose: () => {
                project.select(row.root);
                this.path.value = row.path;
                this.show(false);
              },
            },
          ]
        : [],
    );
    project.watch((kind, prev) => {
      if (kind === "trust" && prev.generation === project.generation) return;
      this.cancel();
      this.path.value = "";
      this.results.reset({ line: 0, column: 0 });
      this.meta.textContent = "";
      if (sections.active === "search") this.schedule();
    });
  }
  show(files: boolean) {
    this.fileMode = files;
    for (const fn of this.modeChanged) fn(files);
    this.mode.textContent = files ? "搜正文" : "文件名";
    this.input.placeholder = files ? "文件名或 path:52" : "搜索内容";
    this.explorer.sections.select("search");
    this.input.focus();
    this.input.select();
    this.schedule(0);
  }
  private flip(button: HTMLButtonElement) {
    button.setAttribute("aria-pressed", String(button.getAttribute("aria-pressed") !== "true"));
    this.schedule(0);
  }
  cancel() {
    this.completed = undefined;
    this.epoch.cancel();
    clearTimeout(this.timer);
    const pending = this.pending;
    if (pending)
      act(() => request("searchCancel", { ticket: pending.root.ticket, id: pending.id }, ok));
    this.pending = undefined;
  }
  private schedule(wait = 145, extend = false) {
    this.cancel();
    this.results.reset({ line: 0, column: 0 });
    if (!extend) this.limit = 500;
    this.timer = window.setTimeout(() => act(() => this.find()), wait);
  }
  private async find() {
    const { project } = this.explorer;
    const root = project.root;
    const pattern = this.pattern.ariaPressed === "true";
    const query =
      this.fileMode && !pattern
        ? parseName(this.input.value)
        : { term: this.input.value, line: 0, column: 0 };
    this.results.reset(query);
    if (!root) {
      this.meta.textContent = "先打开项目";
      return;
    }
    if (!this.fileMode && !query.term) {
      this.meta.textContent = `在 ${root.name} 中搜索`;
      return;
    }
    const id = this.epoch.next(root.ticket.root, project.generation);
    const active = () => this.epoch.active(id, project.root?.ticket.root ?? "", project.generation);
    const ticket = root.ticket;
    const args = { ticket, id };
    this.pending = { root, id };
    const criteria = {
      id,
      term: query.term,
      mode: this.fileMode ? "files" : "text",
      pattern,
      caseSensitive: this.sensitive.ariaPressed === "true",
      path: this.path.value.trim(),
      visibility: {
        hidden: this.hidden.ariaPressed === "true",
        ignored: this.ignored.ariaPressed === "true",
        excluded: false,
      },
      limit: this.limit,
    };
    this.meta.textContent = `正在搜索 ${root.name}…`;
    let finished = false;
    try {
      await request(
        "searchStart",
        {
          ticket,
          query: {
            ...criteria,
            buffers: this.fileMode ? {} : this.buffers(root),
          },
        },
        ok,
      );
      while (active()) {
        const result = await request("searchNext", args, batch);
        if (!active() || result.query !== id) return;
        if (result.hits.length) this.results.append(root, result.hits);
        const count = this.results.items.length;
        this.meta.textContent = `${root.name} · ${count} 项 · ${result.done ? `检查 ${result.scanned}，跳过 ${result.skipped}` : "搜索中…"}`;
        if (result.done) {
          finished = true;
          if (!result.truncated && !this.fileMode && count)
            this.completed = { root, query: { ...criteria, buffers: {} } };
          if (result.truncated) {
            if (this.limit < 10000)
              this.meta.append(
                control("已截断，继续", () => {
                  this.limit = Math.min(10000, this.limit * 4);
                  this.schedule(0, true);
                }),
              );
            else this.meta.append(" · 已截断，请缩小范围");
          }
          return;
        }
      }
    } catch (err) {
      if (active())
        this.meta.textContent =
          err === "command.invalid" && pattern ? "正则表达式无效或过于复杂" : describe(err);
    } finally {
      if (!finished) await request("searchCancel", args, ok).catch(() => {});
      if (active()) this.pending = undefined;
    }
  }
}
