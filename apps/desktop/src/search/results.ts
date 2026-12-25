import type { Hit } from "../../../../contracts/files/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import type { Open } from "../explorer/branches.js";
import { visibleRows } from "../explorer/model.js";
import { fileBadge } from "../explorer/row.js";
import { act } from "../shell/controls.js";
export function parseName(raw: string) {
  const match = raw.match(/^(.*?):([1-9]\d{0,7})(?::([1-9]\d{0,6}))?$/);
  return match
    ? { term: match[1] ?? "", line: Number(match[2]) - 1, column: Number(match[3] ?? 1) - 1 }
    : { term: raw, line: 0, column: 0 };
}
export interface Match {
  root: Root;
  hit: Hit;
}
const step = 46;
export class Results {
  readonly view = node("div", "fill matches");
  readonly items: Match[] = [];
  private inner = node("div", "match-spacer");
  private selected = 0;
  private destination = { line: 0, column: 0 };
  constructor(private open: (target: Open) => unknown) {
    this.view.append(this.inner);
    this.view.role = "listbox";
    this.view.tabIndex = 0;
    this.view.ariaLabel = "搜索结果";
    this.view.onscroll = () => this.paint();
    this.view.onkeydown = (e) => this.key(e);
    new ResizeObserver(() => this.paint()).observe(this.view);
  }
  reset(destination: { line: number; column: number }) {
    this.destination = destination;
    this.items.length = 0;
    this.selected = 0;
    this.inner.replaceChildren();
    this.view.scrollTop = 0;
    this.inner.style.height = "0px";
    this.view.removeAttribute("aria-activedescendant");
  }
  append(root: Root, hits: Hit[]) {
    for (const hit of hits) this.items.push({ root, hit });
    this.inner.style.height = `${this.items.length * step}px`;
    this.paint();
  }
  activate(index: number, pin: boolean) {
    const item = this.items[index];
    if (!item) return;
    const { root, hit } = item;
    const pos = hit.source === "file" ? this.destination : hit;
    act(() =>
      this.open({
        root,
        path: hit.path,
        line: pos.line,
        column: pos.column,
        ...(hit.source !== "file" ? { end: hit.end } : {}),
        pin,
        focus: pin,
        origin: "search",
      }),
    );
  }
  key(e: KeyboardEvent) {
    if (e.isComposing || !this.items.length) return;
    if (e.key === "Enter") {
      e.preventDefault();
      this.activate(this.selected, true);
      return;
    }
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    this.selected = Math.max(
      0,
      Math.min(this.items.length - 1, this.selected + (e.key === "ArrowDown" ? 1 : -1)),
    );
    this.view.scrollTop = Math.max(0, this.selected * step - this.view.clientHeight / 2);
    this.paint();
    this.activate(this.selected, false);
  }
  paint() {
    const [start, end] = visibleRows(
      this.items.length,
      this.view.scrollTop,
      this.view.clientHeight,
      step,
    );
    const frag = document.createDocumentFragment();
    for (let i = start; i < end; i++) {
      const item = this.items[i];
      if (!item) continue;
      const { root, hit } = item;
      const row = node("div", "match");
      row.style.top = `${step * i}px`;
      row.id = `match-${i}`;
      row.role = "option";
      row.setAttribute("aria-selected", String(i === this.selected));
      if (i === this.selected) this.view.setAttribute("aria-activedescendant", row.id);
      const title = node("div", "hstack");
      const name = hit.path.split("/").at(-1) ?? hit.path;
      const path = `${root.name}/${hit.path}`;
      const label =
        hit.source === "file"
          ? name
          : `${name}:${hit.line + 1}:${hit.column + 1}${hit.source === "buffer" ? " •" : ""}`;
      title.append(fileBadge(name), node("span", "truncate", label));
      row.append(
        title,
        node("div", "muted truncate", hit.source === "file" ? path : hit.text.trim()),
      );
      row.title = `${path}\n${hit.text}`;
      row.onclick = () => {
        this.selected = i;
        this.paint();
        this.activate(i, true);
      };
      frag.append(row);
    }
    this.inner.replaceChildren(frag);
  }
}
