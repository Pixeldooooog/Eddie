import type { Change, changes } from "./diff.js";
import { button, element, fileIcon, node } from "./dom.js";
import { type Files, paths, service } from "./sample.js";

function folder(parent: HTMLElement, name: string) {
  const group = node("details", "");
  const summary = node("summary", "");
  const content = node("div", "");
  summary.append(node("span", "folder"), name);
  group.open = true;
  group.append(summary, content);
  parent.append(group);
  return content;
}

export class Sidebar {
  private readonly files = new Map<string, HTMLButtonElement>();
  private readonly reviews = new Map<Change, HTMLButtonElement>();

  constructor(
    open: (path: string) => void,
    private readonly inspect: (change: Change) => void,
  ) {
    const root = folder(element("tree"), "shop");
    const folders = new Map<string, HTMLDivElement>();
    for (const path of paths) {
      const names = path.split("/");
      const name = names.pop() ?? path;
      let parent = root;
      let dir = "";
      for (const part of names) {
        dir += `${part}/`;
        const block = folders.get(dir) ?? folder(parent, part);
        folders.set(dir, block);
        parent = block;
      }
      const item = node("button", "file");
      item.title = path;
      item.type = "button";
      item.append(fileIcon(name), name, node("span", "marker"));
      item.onclick = () => open(path);
      this.files.set(path, item);
      parent.append(item);
    }
    button("treeTab").disabled = false;
    button("changesTab").disabled = false;
  }

  render(files: Files, groups: ReturnType<typeof changes>) {
    const recent = new Set(groups.since.map((item) => item.path));
    for (const [path, entry] of this.files) {
      const marker = entry.querySelector(".marker");
      entry.disabled = files[path] === null;
      if (!marker) continue;
      marker.classList.toggle("changed", recent.has(path));
      marker.textContent = entry.disabled
        ? "D"
        : recent.has(path)
          ? "●"
          : path === service
            ? "M"
            : path === "untracked.md"
              ? "U"
              : "";
    }
    element("stamp").textContent =
      `读取于 ${new Date().toLocaleTimeString("zh-CN", { hour12: false })}`;
    element("summary").textContent =
      `${Object.values(files).filter((value) => value !== null).length} 个文件 · 固定样本`;
    const unique = new Set([...groups.since, ...groups.existing].map((item) => item.path));
    element("count").textContent = String(unique.size);
    const list = element("changes");
    list.replaceChildren(node("h2", "", "打开后 · 来源未确认"));
    this.reviews.clear();
    if (groups.since.length === 0) list.append(node("p", "empty", "尚无新改动。写盘后点刷新。"));
    this.group(groups.since);
    list.append(node("h2", "", "打开前已有"));
    this.group(groups.existing);
  }

  private group(items: Change[]) {
    for (const item of items) {
      const row = node("button", "change");
      row.type = "button";
      row.append(node("code", "", item.path), node("small", "", item.label));
      row.onclick = () => this.inspect(item);
      element("changes").append(row);
      this.reviews.set(item, row);
    }
  }

  select(path: string, review?: Change) {
    element("tree").hidden = !!review;
    element("changes").hidden = !review;
    button("treeTab").setAttribute("aria-pressed", String(!review));
    button("changesTab").setAttribute("aria-pressed", String(!!review));
    for (const [name, row] of this.files) {
      row.setAttribute("aria-current", String(name === path));
      if (name === path && !review) {
        let group = row.closest("details");
        while (group) {
          group.open = true;
          group = group.parentElement?.closest("details") ?? null;
        }
        row.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
    }
    for (const [item, row] of this.reviews)
      row.setAttribute("aria-current", String(item === review));
  }
}
