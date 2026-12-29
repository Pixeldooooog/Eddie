import type { Extension } from "@codemirror/state";
import {
  type Encoding,
  type Mode,
  type Opened,
  opened,
} from "../../../../contracts/documents/index.js";
import { element, node } from "../dom.js";
import type { FileActions } from "../explorer/actions.js";
import { keyOf, type Open, type Target } from "../explorer/branches.js";
import { breadcrumbs } from "../explorer/breadcrumbs.js";
import type { Explorer } from "../explorer/index.js";
import { request } from "../ipc.js";
import type { Search } from "../search/index.js";
import type { Preferences } from "../settings/index.js";
import { act, ask, report, status } from "../shell/controls.js";
import type { Project } from "../workspace.js";
import { DocumentTab, release } from "./document.js";
import { Navigation } from "./history.js";
import { OpenGate } from "./model.js";
import { Pane } from "./pane.js";
import { renderPosition, renderTabs } from "./tabs.js";

type Listener = (tab: DocumentTab) => void;
export class Editor {
  readonly project: Project;
  readonly docs = new Map<string, DocumentTab>();
  readonly panes: Pane[] = [];
  readonly navigation = new Navigation();
  readonly gate = new OpenGate();
  readonly views = node("div", "editor-views");
  readonly onCommit = new Set<Listener>();
  readonly onSaved = new Set<Listener>();
  readonly onOpen = new Set<Listener>();
  readonly onClose = new Set<Listener>();
  readonly onLanguage = new Set<Listener>();
  readonly onRender = new Set<Listener>();
  readonly onSelection = new Set<Listener>();
  readonly beforeGuard = new Set<() => Promise<void>>();
  readonly beforeDiscard = new Set<(tab: DocumentTab) => Promise<void>>();
  readonly configure = new Set<(pane: Pane, tab: DocumentTab) => Extension>();
  active: Pane;
  special: (target: Open, info: Exclude<Opened, { kind: "text" }>) => unknown = (_, info) =>
    status(
      info.kind === "binary"
        ? "二进制文件"
        : info.kind === "large"
          ? "需要分块阅读"
          : "请选择文件编码",
    );
  formatOnSave: (() => Promise<void>) | undefined;
  save: ((tab: DocumentTab) => Promise<boolean>) | undefined;
  showConflict: ((tab: DocumentTab) => unknown) | undefined;
  chooseLanguage: ((tab: DocumentTab) => unknown) | undefined;
  reopenEncoding: ((tab: DocumentTab) => unknown) | undefined;
  overlay: (() => void) | undefined;
  private queue = 0;
  private refreshTimer = 0;
  constructor(
    readonly explorer: Explorer,
    readonly prefs: Preferences,
    actions: FileActions,
    search: Search,
  ) {
    const { project, shell } = explorer;
    this.project = project;
    element("pages").append(this.views);
    this.active = this.create();
    explorer.open = (target) => this.open(target);
    actions.before = (row) =>
      ![...this.docs.values()].some(
        (tab) => tab.belongs(row) && (tab.dirty || tab.model.isComposing || tab.saving),
      );
    actions.after = (old, next) => this.moved(old, next);
    search.buffers = (root) =>
      Object.fromEntries(
        [...this.docs.values()]
          .filter(
            (tab) =>
              tab.target.root.ticket.token === root.ticket.token &&
              tab.dirty &&
              !tab.model.isComposing,
          )
          .map((tab) => [tab.target.path, tab.model.doc.toString()]),
      );
    prefs.watch(() => this.reconfigure());
    project.before(() => this.guardAll());
    project.watch((kind, old) => {
      if (kind === "active") return;
      if (project.generation !== old.generation) this.reset();
      else this.reconfigure();
      this.render();
    });
    const add = (id: string, title: string, key: string, run: () => unknown) =>
      shell.add({ id, title, key, group: "视图", run });
    add("editor.split", "切换分屏", "⌘\\", () => this.split());
    add("editor.back", "后退", "⌃-", () => this.navigate(true));
    add("editor.forward", "前进", "⌃⇧_", () => this.navigate(false));
    add("editor.close", "关闭当前标签", "⌘W", () => this.close(this.current));
    add("editor.reopen", "重新打开已关闭的标签", "⇧⌘T", () => {
      const item = this.navigation.reopen();
      if (item) return this.open(item);
    });
    add("editor.next", "下一标签", "⌃Tab", () => this.cycle(1));
    add("editor.previous", "上一标签", "⌃⇧Tab", () => this.cycle(-1));
    this.render();
  }
  get current() {
    return this.overlay ? undefined : this.active.current;
  }
  get view() {
    return this.overlay ? undefined : this.active.view;
  }
  writable(tab: DocumentTab) {
    return !!tab.lease && !!this.project.rootFor(tab.target.root.ticket)?.trusted;
  }
  private create() {
    const pane = new Pane(String(++this.queue), {
      allowed: (tab) => this.writable(tab),
      focus: (target) => {
        if (this.active !== target) {
          this.active = target;
          this.render();
        }
      },
      selected: (target) => {
        if (this.active !== target || this.refreshTimer) return;
        this.refreshTimer = requestAnimationFrame(() => {
          this.refreshTimer = 0;
          renderPosition(this);
          const doc = this.current;
          if (doc) for (const fn of this.onSelection) fn(doc);
        });
      },
      configure: (group, tab) => Array.from(this.configure, (fn) => fn(group, tab)),
    });
    this.panes.push(pane);
    this.views.append(pane.dom);
    return pane;
  }
  private track(tab: DocumentTab) {
    this.docs.set(tab.key, tab);
    tab.lastDirty = tab.dirty;
    tab.model.onCommit(() => {
      tab.mark();
      let update = tab.lastDirty !== tab.dirty;
      tab.lastDirty = tab.dirty;
      for (const pane of this.panes)
        if (pane.preview === tab) {
          pane.preview = undefined;
          update = true;
        }
      if (update) this.render();
      for (const fn of this.onCommit) fn(tab);
    });
    for (const fn of this.onOpen) fn(tab);
  }
  private drop(tab: DocumentTab) {
    if (this.panes.some((p) => p.tabs.includes(tab))) return;
    if (this.docs.get(tab.key) === tab) this.docs.delete(tab.key);
    for (const fn of this.onClose) fn(tab);
    act(() => tab.release());
  }
  private reset() {
    this.overlay?.();
    this.gate.reset();
    this.navigation.clear();
    for (const pane of this.panes) pane.dispose();
    this.panes.length = 0;
    this.active = this.create();
    for (const doc of this.docs.values()) for (const fn of this.onClose) fn(doc);
    this.docs.clear();
  }
  reconfigure() {
    for (const pane of this.panes) pane.reconfigure();
  }
  async open(
    target: Open,
    back = false,
    options: { mode?: Mode; encoding?: Encoding; reload?: boolean } = {},
  ) {
    const pane = this.active;
    if (pane.current?.model.isComposing) throw "service.busy";
    const seq = this.gate.begin(pane.id);
    const { root, path } = target;
    this.project.check(root.ticket);
    const location = { ticket: root.ticket, path };
    const before = pane.address();
    let doc = this.docs.get(keyOf(target));
    if (!doc || options.reload) {
      const mode = options.mode ?? (target.pin ? "pinned" : "preview");
      const loaded = await request(
        "read",
        { location, mode, ...(options.encoding ? { encoding: options.encoding } : {}) },
        opened,
      );
      const free = () => {
        if (loaded.kind === "text" && loaded.document.lease)
          act(() => release(target, loaded.document.lease as string));
      };
      if (
        !this.gate.isCurrent(seq) ||
        !this.project.rootFor(root.ticket) ||
        !this.panes.includes(pane)
      ) {
        free();
        return;
      }
      if (loaded.kind !== "text") return this.special(target, loaded);
      if (doc && options.reload) {
        if (this.docs.get(doc.key) !== doc || doc.dirty || doc.saving || doc.model.isComposing) {
          free();
          doc.conflict = true;
          this.render();
          throw "file.changed";
        }
        const fresh = new DocumentTab({ root, path }, loaded.document);
        this.replace(doc, fresh);
        return;
      }
      doc =
        this.docs.get(keyOf(target)) ??
        [...this.docs.values()].find((d) => d.disk.id === loaded.document.disk.id);
      if (doc) free();
      else {
        doc = new DocumentTab({ root, path }, loaded.document);
        this.track(doc);
      }
    }
    this.overlay?.();
    if (!back) this.navigation.push(before, target);
    const replaced = pane.preview;
    if (!pane.tabs.includes(doc) && !target.pin) {
      if (replaced && !replaced.dirty && !replaced.saving && !replaced.model.isComposing) {
        pane.remove(replaced);
        this.drop(replaced);
      }
      pane.preview = doc;
    }
    if (target.pin && pane.preview === doc) pane.preview = undefined;
    pane.activate(doc, target);
    if (target.focus || this.active === pane) this.active = pane;
    this.project.select(this.project.rootFor(doc.target.root.ticket) ?? doc.target.root);
    this.render();
    status(doc.owner ? `只读 · 由窗口 ${doc.owner} 编辑` : "");
    if (target.origin && target.origin !== "search")
      this.explorer.branches.reveal(doc.target).catch(report);
  }
  replace(old: DocumentTab, fresh: DocumentTab) {
    if (this.docs.get(old.key) !== old) throw "command.stale";
    fresh.model.version = old.model.version + 1;
    fresh.mark(true);
    for (const fn of this.onClose) fn(old);
    this.docs.delete(old.key);
    this.track(fresh);
    for (const pane of this.panes) {
      const index = pane.tabs.indexOf(old);
      if (index < 0) continue;
      const current = pane.current;
      const address = pane.address();
      const preview = pane.preview === old;
      pane.remove(old);
      pane.activate(
        fresh,
        current === old && address ? { ...address, focus: false } : fresh.target,
      );
      if (preview) pane.preview = fresh;
      if (current && current !== old) pane.activate(current, current.target);
      pane.tabs.splice(pane.tabs.indexOf(fresh), 1);
      pane.tabs.splice(index, 0, fresh);
    }
    act(() => old.release());
    this.render();
  }
  private async moved(old: Target, next?: Target) {
    for (const doc of [...this.docs.values()]) {
      if (!doc.belongs(old)) continue;
      const visible = this.current === doc;
      const pos = this.active.address();
      for (const p of this.panes) p.remove(doc);
      this.drop(doc);
      if (next && visible)
        await this.open({
          ...pos,
          root: next.root,
          path: next.path + doc.target.path.slice(old.path.length),
          pin: true,
        });
    }
    this.render();
  }
  pin(tab: DocumentTab) {
    if (this.active.preview === tab) this.active.preview = undefined;
    this.render();
  }
  async close(tab?: DocumentTab) {
    if (!tab) {
      this.overlay?.();
      return;
    }
    const pane = this.active;
    for (const fn of this.beforeGuard) await fn();
    this.gate.begin(pane.id);
    if (!this.panes.some((p) => p !== pane && p.tabs.includes(tab)) && !(await this.guard(tab)))
      return;
    if (!pane.tabs.includes(tab)) return;
    this.navigation.remember(tab === pane.current ? (pane.address() ?? tab.target) : tab.target);
    pane.remove(tab);
    this.drop(tab);
    if (!pane.tabs.length && this.panes.length === 2) this.removePane(pane);
    this.render();
    this.view?.focus();
  }
  private async guard(tab: DocumentTab) {
    if (tab.model.isComposing || tab.saving) throw "service.busy";
    if (!tab.dirty) return true;
    const answer = await ask(
      "文件尚未保存",
      tab.target.path,
      this.save ? ["放弃修改", "保存"] : ["放弃修改"],
    );
    if (answer === 0) {
      for (const discard of this.beforeDiscard) await discard(tab);
      return true;
    }
    if (answer === 1 && this.save) return (await this.save(tab)) && !tab.dirty;
    return false;
  }
  async guardAll() {
    for (const fn of this.beforeGuard) await fn();
    for (const tab of this.docs.values()) if (!(await this.guard(tab))) return false;
    return true;
  }
  private removePane(pane: Pane) {
    const other = this.panes.find((p) => p !== pane);
    if (!other) return;
    this.gate.begin(pane.id);
    const current = other.current;
    for (const tab of pane.tabs) if (!other.tabs.includes(tab)) other.activate(tab, tab.target);
    this.panes.splice(this.panes.indexOf(pane), 1);
    pane.dispose();
    if (current) other.activate(current, current.target);
    this.active = other;
  }
  split() {
    if (!this.current || this.current.model.isComposing) return;
    if (this.panes.length === 2) this.removePane(this.active);
    else {
      const doc = this.current;
      const next = this.create();
      const address = this.active.address();
      this.active = next;
      next.activate(doc, { ...doc.target, ...address, focus: true });
    }
    this.render();
    this.view?.focus();
  }
  cycle(by: number) {
    const tabs = this.active.tabs;
    if (!this.current || !tabs.length) return;
    const tab = tabs[(tabs.indexOf(this.current) + by + tabs.length) % tabs.length];
    if (tab) return this.open({ ...tab.target, focus: true });
  }
  navigate(back: boolean) {
    const target = this.navigation.step(back, this.active.address());
    if (target) return this.open(target, true);
  }
  render() {
    const tab = this.current;
    this.views.hidden = !this.docs.size;
    element("welcome").hidden = !!this.docs.size;
    for (const pane of this.panes) pane.dom.classList.toggle("focused", this.active === pane);
    renderTabs(this);
    renderPosition(this);
    if (tab) {
      this.explorer.showPath(tab.target);
      for (const fn of this.onRender) fn(tab);
    } else {
      this.explorer.current = undefined;
      breadcrumbs(undefined, () => {});
    }
  }
}
