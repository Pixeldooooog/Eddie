import { node } from "../dom.js";
import { act, dialog, field } from "../shell/controls.js";
import type { Action } from "../shell/shortcuts.js";

export type Option = {
  title: string;
  hint?: string;
  key?: string;
  keywords?: string;
  choose: () => unknown;
};
export function filter(items: Option[], input: string) {
  const terms = input.trim().toLowerCase().split(/\s+/);
  return items.filter((x) => {
    const text = [x.title, x.hint, x.key, x.keywords].join(" ").toLowerCase();
    return terms.every((term) => text.includes(term));
  });
}
export function picker(title: string, items: Option[], query = "", hint = "输入关键词…") {
  const { box, content } = dialog(title, "palette");
  const input = field(title, hint, query);
  const list = node("div", "palette-results");
  const select = (item: Option) => {
    box.close();
    queueMicrotask(() => act(item.choose));
  };
  let selected = 0,
    options = items;
  const highlight = (index: number) => {
    const previous = list.children.item(selected);
    previous?.removeAttribute("aria-current");
    selected = (index + options.length) % Math.max(options.length, 1);
    const next = list.children.item(selected);
    next?.setAttribute("aria-current", "true");
    next?.scrollIntoView({ block: "nearest" });
  };
  const draw = () => {
    options = filter(items, input.value);
    list.replaceChildren();
    options.forEach((item, i) => {
      const b = node("button", "palette-option");
      b.type = "button";
      b.tabIndex = -1;
      b.append(node("span", "truncate", item.title));
      if (item.hint) b.append(node("span", "muted truncate push", item.hint));
      if (item.key) b.append(node("kbd", "", item.key));
      b.onclick = () => select(item);
      b.onpointermove = () => {
        if (i !== selected) highlight(i);
      };
      list.append(b);
    });
    if (!options.length) list.append(node("p", "hint", "未找到匹配项"));
    highlight(0);
  };
  input.oninput = draw;
  input.onkeydown = (e) => {
    if (e.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      highlight(selected + (e.key === "ArrowDown" ? 1 : -1));
    }
    if (e.key === "Enter") {
      const item = options[selected];
      if (item) {
        e.preventDefault();
        select(item);
      }
    }
  };
  content.append(input, list);
  box.showModal();
  draw();
  input.focus();
  input.select();
}
export function fromAction(action: Omit<Action, "run">, run: (id: string) => void): Option {
  return {
    title: action.title,
    hint: action.group ?? "",
    key: action.key ?? "",
    keywords: `${action.id} ${action.keywords ?? ""}`,
    choose: () => run(action.id),
  };
}
