import { describe } from "../../../../contracts/commands/index.js";
import { type Entry, events, page, type Visibility } from "../../../../contracts/files/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { request } from "../ipc.js";
import { act } from "../shell/controls.js";
import type { Project } from "../workspace.js";

export type Target = { root: Root; path: string };
export type Open = Target & {
  pin?: boolean;
  focus?: boolean;
  line?: number;
  column?: number;
  end?: number;
  origin?: string;
};
export type TreeItem = Target & { entry: Entry; key: string };
export type Row = TreeItem & {
  level: number;
  label: string;
  expanded: boolean;
  more?: boolean;
  hint?: string;
};
type Branch = {
  target: Target;
  children: TreeItem[];
  revision: string;
  total: number;
  loading?: Promise<void> | undefined;
  error?: string;
  skipped?: number;
};
export const keyOf = ({ root, path }: Target) => `${root.ticket.root}/${path}`;
export function targetAt(root: Root, path: string): Target {
  return { root, path };
}
export function parentPath(path: string) {
  return path.substring(0, Math.max(0, path.lastIndexOf("/")));
}
export function rootItem(root: Root): TreeItem {
  const target = { root, path: root.singleFile ? root.name : "" };
  return {
    ...target,
    key: keyOf(target),
    entry: {
      name: root.name,
      id: root.ticket.root,
      kind: root.singleFile ? "file" : "directory",
      ignored: false,
      excluded: false,
      hidden: false,
    },
  };
}
export class Branches {
  private store = new Map<string, Branch>();
  private sequences = new Map<string, number>();
  private expanded = new Set<string>();
  private rotation = 0;
  visibility: Visibility = { hidden: false, ignored: false, excluded: false };
  reverse = false;
  compact = true;
  constructor(
    private project: Project,
    private changed: () => void,
  ) {}
  reset() {
    this.store.clear();
    this.expanded.clear();
    this.sequences.clear();
    for (const root of this.project.state.roots)
      if (!root.singleFile) act(() => this.expand(rootItem(root)));
    this.changed();
  }
  private cache(target: Target) {
    const key = keyOf(target);
    let branch = this.store.get(key);
    if (!branch) {
      branch = { target, children: [], revision: "", total: 0 };
      this.store.set(key, branch);
    }
    return branch;
  }
  private evict() {
    let count = 0;
    for (const branch of this.store.values()) count += branch.children.length;
    if (count < 40000 && this.store.size <= 180) return;
    for (const [key, branch] of this.store) {
      if (!this.expanded.has(key) && !branch.loading) {
        count -= branch.children.length;
        this.store.delete(key);
        if (count < 24000 && this.store.size < 128) break;
      }
    }
  }
  async load(target: Target, append = false) {
    const branch = this.cache(target);
    if (branch.loading) return branch.loading;
    const { root, path } = target;
    const { ticket } = root;
    const key = keyOf(target);
    const perform = async () => {
      const offset = append ? branch.children.length : 0;
      const desired = append ? offset + 1 : Math.max(1, branch.children.length);
      let revision = append ? branch.revision : null;
      let at = offset;
      const collected: TreeItem[] = [];
      while (true) {
        const result = await request(
          "directory",
          {
            location: { ticket, path },
            offset: at,
            visibility: this.visibility,
            reverse: this.reverse,
            revision,
          },
          page,
        );
        if (this.store.get(key) !== branch) return;
        this.project.check(ticket);
        if (result.offset !== at || (revision && result.revision !== revision))
          throw "file.changed";
        revision = result.revision;
        for (const entry of result.entries) {
          const child = { root, path: path ? `${path}/${entry.name}` : entry.name };
          collected.push({ ...child, entry, key: keyOf(child) });
        }
        at += result.entries.length;
        if (at >= desired || at >= result.total || !result.entries.length) {
          if (append) branch.children.push(...collected);
          else branch.children = collected;
          branch.revision = revision;
          branch.total = result.total;
          branch.skipped = result.skipped;
          delete branch.error;
          break;
        }
      }
    };
    branch.loading = perform()
      .catch((err) => {
        if (err === "file.changed" && append && this.store.get(key) === branch) {
          setTimeout(() => act(() => this.load(target)), 0);
          return;
        }
        branch.error = describe(err);
      })
      .finally(() => {
        branch.loading = undefined;
        if (this.store.get(key) === branch) {
          this.evict();
          this.changed();
        }
      });
    return branch.loading;
  }
  async expand(target: Target) {
    const branch = this.cache(target);
    this.expanded.add(keyOf(target));
    if (!branch.revision || branch.error) await this.load(target);
    else this.changed();
  }
  collapse(item: TreeItem) {
    this.expanded.delete(item.key);
    this.changed();
  }
  refresh() {
    const open = Array.from(this.store.entries()).filter(([key]) => this.expanded.has(key));
    this.store.clear();
    for (const [key, branch] of open) {
      this.store.set(key, { ...branch, loading: undefined });
      act(() => this.load(branch.target));
    }
    this.changed();
  }
  async reveal(target: Target) {
    const { root, path } = target;
    if (root.singleFile) return;
    const parts = path.split("/").filter(Boolean);
    let parent = targetAt(root, "");
    if (!parts.length) await this.expand(parent);
    for (const name of parts) {
      await this.expand(parent);
      const current = this.cache(parent);
      while (
        !current.children.some((c) => c.entry.name === name) &&
        current.children.length < current.total
      ) {
        const before = current.children.length;
        await this.load(parent, true);
        if (before === current.children.length) break;
      }
      const match = current.children.find((c) => c.entry.name === name);
      if (!match) throw "file.missing";
      parent = match;
    }
  }
  rows(term: string) {
    const rows: Row[] = [];
    const visit = (item: TreeItem, level: number) => {
      let label = item.entry.name;
      let branch = this.store.get(item.key);
      let expanded = this.expanded.has(item.key);
      while (
        this.compact &&
        item.path &&
        expanded &&
        branch?.total === 1 &&
        branch.children[0]?.entry.kind === "directory"
      ) {
        item = branch.children[0];
        label += `/${item.entry.name}`;
        branch = this.store.get(item.key);
        expanded = this.expanded.has(item.key);
      }
      const hint =
        branch?.error ??
        (branch?.loading ? "加载中…" : branch?.skipped ? `已略过 ${branch.skipped} 项` : "");
      const show = !term || item.path.toLowerCase().includes(term) || !item.path;
      if (show) rows.push({ ...item, label, level, expanded, hint });
      if (!expanded || !branch) return;
      for (const child of branch.children) visit(child, level + 1);
      if (branch.children.length < branch.total)
        rows.push({
          ...item,
          key: `${item.key}\0more`,
          label: `继续加载 · ${branch.children.length} / ${branch.total}`,
          level: level + 1,
          more: true,
          hint: branch.error ?? (branch.loading ? "加载中…" : ""),
          expanded: false,
        });
    };
    for (const root of this.project.state.roots) visit(rootItem(root), 0);
    return rows;
  }
  async poll() {
    for (const root of this.project.state.roots) {
      const { ticket } = root;
      const all = Array.from(this.store.values()).filter(
        (branch) =>
          branch.target.root.ticket.token === ticket.token &&
          branch.revision &&
          this.expanded.has(keyOf(branch.target)),
      );
      if (!all.length) continue;
      const start = this.rotation % all.length;
      const watching = all.slice(start).concat(all.slice(0, start)).slice(0, 128);
      const last = this.sequences.get(ticket.token) ?? 0;
      const known = watching.map((b) => ({ path: b.target.path, revision: b.revision }));
      const result = await request("watch", { ticket, known, last }, events);
      this.project.check(ticket);
      this.sequences.set(ticket.token, result.sequence);
      for (const branch of watching) {
        if (result.overflow || result.changed.includes(branch.target.path))
          await this.load(branch.target);
      }
    }
    this.rotation += 128;
  }
}
