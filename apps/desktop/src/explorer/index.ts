import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { Preferences } from "../settings/index.js";
import { act, control, field, report, status } from "../shell/controls.js";
import type { Shell } from "../shell/index.js";
import type { Sections } from "../shell/sections.js";
import type { Project } from "../workspace.js";
import { Branches, keyOf, type Open, parentPath, type Row, type Target } from "./branches.js";
import { breadcrumbs } from "./breadcrumbs.js";
import { type Gesture, openMode, TreeCursor, visibleRows } from "./model.js";
import { rowElement } from "./row.js";

const height = 25;
export class Explorer {
  readonly branches: Branches;
  readonly tree = node("div", "file-tree");
  readonly cursor = new TreeCursor();
  readonly toolbar = node("div", "bar tree-tools");
  private filter = field("筛选已展开目录", "筛选已展开项");
  private spacer = node("div", "tree-spacer");
  private rows: Row[] = [];
  private empty = node("div", "tree-empty");
  private refreshFrame = 0;
  private visibleRange = "";
  private checking = false;
  private lastClick = { key: "", time: 0 };
  private timer: number;
  private observer: ResizeObserver;
  current: Target | undefined;
  open: (target: Open) => unknown = (target) => this.showPath(target);
  context: (row: Row) => unknown = () => {};
  menu: (row: Row, event: MouseEvent) => unknown = (row) => this.context(row);
  decorate: (row: Row, button: HTMLElement) => void = () => {};
  constructor(
    readonly project: Project,
    readonly shell: Shell,
    readonly sections: Sections,
    prefs: Preferences,
  ) {
    this.branches = new Branches(project, () => this.refresh());
    const page = sections.add("files", "目录", () => this.paint(true));
    this.tree.role = "tree";
    this.tree.tabIndex = 0;
    this.tree.dataset.focus = "";
    this.tree.setAttribute("aria-label", "项目目录");
    this.tree.setAttribute("aria-multiselectable", "true");
    this.tree.append(this.spacer);
    this.tree.onscroll = () => this.paint();
    this.tree.onkeydown = (e) => this.key(e);
    this.filter.oninput = () => this.applyFilter();
    this.filter.onkeydown = (e) => {
      if (e.isComposing) return;
      if (e.key === "Escape") {
        this.filter.value = "";
        this.applyFilter();
        this.tree.focus();
      }
      if (e.key === "ArrowDown" || e.key === "Enter") {
        this.tree.focus();
        if (e.key === "Enter") this.activate("enter");
      }
    };
    this.empty.append(
      node("p", "hint", "打开项目，浏览文件与目录。"),
      control("打开文件或文件夹", () => shell.run("workspace.open"), "folder", false, "primary"),
    );
    this.toolbar.append(
      this.filter,
      control("定位当前文件", () => this.locate(), "target", true),
      control("排序与可见项", () => this.options(), "settings", true),
      control("刷新已展开目录", () => this.reload(), "refresh", true),
    );
    page.append(this.toolbar, this.tree, this.empty);
    const preferences = () => {
      const tree = this.branches,
        old = JSON.stringify([tree.visibility, tree.compact]);
      tree.visibility.hidden = prefs.value("explorer.hidden") === true;
      tree.visibility.ignored = prefs.value("explorer.ignored") === true;
      tree.compact = prefs.value("explorer.compact") !== false;
      if (old !== JSON.stringify([tree.visibility, tree.compact])) this.reload();
    };
    prefs.watch(preferences);
    preferences();
    shell.add({
      id: "tree.focus",
      title: "定位当前文件",
      group: "视图",
      key: "⇧⌘E",
      run: () => this.locate(),
    });
    shell.add({
      id: "tree.filter",
      title: "筛选已展开项",
      group: "视图",
      key: "⌥⌘F",
      run: () => {
        sections.select("files");
        this.filter.focus();
      },
    });
    project.watch((kind, previous) => {
      if (kind === "active" || previous.generation === project.generation) return;
      this.current = undefined;
      this.filter.value = "";
      this.cursor.filter("", 0);
      breadcrumbs(undefined, () => {});
      this.branches.reset();
      this.refresh();
      this.openSingle();
    });
    this.observer = new ResizeObserver(() => this.paint(true));
    this.observer.observe(this.tree);
    this.timer = window.setInterval(() => act(() => this.poll()), 1650);
    this.branches.reset();
    this.refresh();
    queueMicrotask(() => this.openSingle());
  }
  private openSingle() {
    const root = this.project.root;
    if (root?.singleFile) act(() => this.open({ root, path: root.name, pin: true, focus: true }));
  }
  private async poll() {
    if (this.checking || document.hidden || this.tree.hidden || !this.tree.clientWidth) return;
    this.checking = true;
    try {
      await this.branches.poll();
    } finally {
      this.checking = false;
    }
  }
  private options() {
    const branches = this.branches;
    const options = [
      [
        "名称降序",
        branches.reverse,
        () => {
          branches.reverse = !branches.reverse;
        },
      ],
      [
        "紧凑目录",
        branches.compact,
        () => {
          branches.compact = !branches.compact;
        },
      ],
      ...(["hidden", "ignored", "excluded"] as const).map(
        (key) =>
          [
            { hidden: "隐藏文件", ignored: "忽略文件", excluded: "排除目录" }[key],
            branches.visibility[key],
            () => {
              branches.visibility[key] = !branches.visibility[key];
            },
          ] as const,
      ),
    ] as const;
    import("../commands/palette.js")
      .then(({ picker }) =>
        picker(
          "目录显示 · 当前窗口",
          options.map(([title, on, set]) => ({
            title,
            hint: on ? "已开启" : "已关闭",
            choose: () => {
              set();
              this.reload();
            },
          })),
        ),
      )
      .catch(report);
  }
  private applyFilter() {
    const scroll = this.cursor.filter(this.filter.value, this.tree.scrollTop);
    this.rebuild();
    this.tree.scrollTop = scroll;
    this.paint(true);
  }
  get selected() {
    return this.rows.filter((row) => this.cursor.selected.has(row.key) && !row.more);
  }
  get focused() {
    return this.rows.find((row) => row.key === this.cursor.focus);
  }
  private key(e: KeyboardEvent) {
    if (e.isComposing) return;
    const row = this.focused;
    const index = row ? this.rows.indexOf(row) : -1;
    switch (e.key) {
      case "ArrowDown":
      case "ArrowUp":
      case "Home":
      case "End": {
        const step =
          e.key === "End"
            ? this.rows.length
            : e.key === "Home"
              ? -this.rows.length
              : e.key === "ArrowDown"
                ? 1
                : -1;
        this.cursor.move(step, e.shiftKey);
        this.center();
        if (!e.shiftKey) this.activate("arrow");
        break;
      }
      case "ArrowRight": {
        if (row?.more || (row?.entry.kind === "directory" && !row.expanded)) this.activate("enter");
        else if (row?.expanded && this.rows[index + 1]?.level === row.level + 1) {
          this.cursor.move(1);
          this.center();
        }
        break;
      }
      case "ArrowLeft": {
        if (!row) return;
        if (row.expanded) this.branches.collapse(row);
        else {
          const prev = this.rows.slice(0, index).findLast((i) => i.level < row.level);
          if (prev) {
            this.cursor.select(prev.key);
            this.center();
          }
        }
        break;
      }
      case "Enter":
        this.activate("enter");
        break;
      case " ":
        if (row) {
          this.cursor.select(row.key, false, true);
          this.paint(true);
        }
        break;
      case "ContextMenu":
      case "F10":
        if (row) act(() => this.context(row));
        break;
      case "/":
        this.filter.focus();
        break;
      case "Escape":
        this.filter.value = "";
        this.applyFilter();
        break;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  }
  activate(gesture: Gesture) {
    const row = this.focused;
    if (!row) return;
    this.project.select(row.root);
    if (row.more) {
      if (gesture !== "arrow") act(() => this.branches.load(row, true));
      return;
    }
    const mode = openMode(gesture, row.entry.kind);
    if (mode) {
      act(() => this.open({ root: row.root, path: row.path, ...mode }));
      return;
    }
    if (gesture === "arrow") return;
    if (row.entry.kind !== "directory") {
      status("链接和特殊文件只显示名称");
      return;
    }
    if (row.expanded) this.branches.collapse(row);
    else act(() => this.branches.expand(row));
  }
  private center() {
    const index = this.rows.findIndex((r) => r.key === this.cursor.focus);
    const top = index * height,
      bottom = top + height;
    if (top < this.tree.scrollTop) this.tree.scrollTop = top;
    else if (bottom > this.tree.scrollTop + this.tree.clientHeight)
      this.tree.scrollTop = bottom - this.tree.clientHeight;
    this.paint(true);
  }
  showPath(target: Target) {
    this.current = target;
    breadcrumbs(target, (t) => this.locate(t));
  }
  async locate(target = this.current) {
    this.sections.select("files");
    if (!target) return;
    this.project.check(target.root.ticket);
    this.filter.value = "";
    this.applyFilter();
    await this.branches.reveal(target);
    this.rebuild();
    const match =
      this.rows.find((r) => r.key === keyOf(target)) ??
      this.rows.find(
        (r) =>
          r.root.ticket.root === target.root.ticket.root && r.path.startsWith(`${target.path}/`),
      );
    if (!match) {
      status("目录中的目标被过滤或已移走");
      return;
    }
    this.cursor.select(match.key);
    this.center();
  }
  reload() {
    this.branches.refresh();
  }
  refresh() {
    if (this.refreshFrame) return;
    this.refreshFrame = requestAnimationFrame(() => {
      this.refreshFrame = 0;
      this.rebuild();
    });
  }
  private rebuild() {
    this.rows = this.branches.rows(this.cursor.term);
    this.cursor.replace(this.rows.map((r) => r.key));
    this.empty.hidden = !!this.project.state.roots.length;
    this.tree.hidden = this.toolbar.hidden = !this.empty.hidden;
    this.spacer.style.height = `${this.rows.length * height}px`;
    this.paint(true);
  }
  paint(force = false) {
    if (!this.tree.clientHeight) return;
    const [start, end] = visibleRows(
      this.rows.length,
      this.tree.scrollTop,
      this.tree.clientHeight,
      height,
    );
    const range = `${start}-${end}`;
    if (!force && range === this.visibleRange) return;
    this.visibleRange = range;
    this.tree.removeAttribute("aria-activedescendant");
    const fragment = document.createDocumentFragment();
    for (let i = start; i < end; i++) {
      const row = this.rows[i];
      if (!row) continue;
      const item = this.build(row, i);
      fragment.append(item);
      if (row.more && !row.hint && !this.cursor.term) act(() => this.branches.load(row, true));
    }
    this.spacer.replaceChildren(fragment);
  }
  private build(row: Row, index: number) {
    const item = rowElement(this, row, index, height);
    item.onmousedown = (e) => {
      if (e.button === 0 && !item.draggable) e.preventDefault();
    };
    item.onclick = (e) => {
      this.tree.focus({ preventScroll: true });
      this.cursor.select(row.key, e.shiftKey, e.metaKey || e.ctrlKey);
      this.paint(true);
      if (e.shiftKey || e.metaKey || e.ctrlKey) return;
      const double =
        this.lastClick.key === row.key && performance.now() - this.lastClick.time < 420;
      this.lastClick = { key: row.key, time: performance.now() };
      if (double && row.entry.kind === "directory") return;
      this.activate(double ? "double" : "single");
    };
    item.oncontextmenu = (e) => {
      e.preventDefault();
      if (!this.cursor.selected.has(row.key)) this.cursor.select(row.key);
      this.paint(true);
      act(() => this.menu(row, e));
    };
    this.decorate(row, item);
    return item;
  }
  directory(root: Root, path: string) {
    return this.branches.load({ root, path: parentPath(path) });
  }
  dispose() {
    clearInterval(this.timer);
    this.observer.disconnect();
    cancelAnimationFrame(this.refreshFrame);
  }
}
