import type { Comparison, Hunk } from "../../../../contracts/changes/index.js";
import { node } from "../dom.js";
import { control, dialog } from "../shell/controls.js";
import { allBlocks, type PickBlocks, selections } from "./protocol.js";

function lane(value: string, line: number, add: boolean) {
  const label = add ? "新" : "原";
  const column = node("div", add ? "delta-add" : "delta-sub");
  const code = node("pre", "", value);
  code.tabIndex = 0;
  code.setAttribute("aria-label", `${label}文件第 ${line + 1} 行`);
  column.append(node("span", "", `${add ? "+" : "−"} ${line + 1}`), code);
  if (value && !/[\r\n]$/.test(value)) column.append(node("small", "", "末尾无换行"));
  return column;
}
export function difference(h: Hunk) {
  const body = node("div", "change-block");
  if (h.removed) body.append(lane(h.removed, h.old, false));
  else body.append(node("div", "gap"));
  if (h.added) body.append(lane(h.added, h.new, true));
  else body.append(node("div", "gap"));
  return body;
}
function check(label: string, selected: boolean, toggle: (on: boolean) => void) {
  const wrapper = node("label", "hstack");
  const input = node("input", "");
  input.type = "checkbox";
  input.checked = selected;
  input.onchange = () => toggle(input.checked);
  wrapper.append(input, node("span", "truncate", label));
  wrapper.title = label;
  return { wrapper, input };
}
export interface Inspect {
  title: string;
  message: string;
  action?: string;
  edit?: (line: number) => void;
  conflict?: () => void;
  send?: (item: Comparison, indices: number[]) => void;
}
export function inspectBlocks(rows: Comparison[], options: Inspect): Promise<PickBlocks[]> {
  const { box, content } = dialog(options.title, "review-sheet");
  const tools = node("div", "hstack review-tools");
  const pages = node("div", "change-scroll");
  const footer = node("div", "choices");
  const count = node("strong", "truncate");
  const selectable = Boolean(options.action || options.send);
  const selected = options.action && !options.send ? allBlocks(rows) : new Set<string>();
  let answer: PickBlocks[] = [];
  const apply = control(
    options.action ?? "确认",
    () => {
      answer = selections(rows, selected);
      if (answer.length) box.close();
    },
    undefined,
    false,
    "primary",
  );
  const mode = control("行内", () => {
    const inline = pages.classList.toggle("inline");
    mode.textContent = inline ? "并排" : "行内";
  });
  const refresh = () => {
    const files = selections(rows, selected).length;
    count.textContent = selectable
      ? `已选 ${files}/${rows.length} 个文件 · ${selected.size} 处`
      : `${rows.length} 个文件`;
    apply.disabled = !selected.size;
  };
  const list = () => {
    pages.replaceChildren();
    for (const [n, item] of rows.entries()) {
      const group = node("details", "change-file");
      const heading = node("summary", "");
      const caption = node("span", "truncate", item.path);
      caption.title = item.path;
      const keys = Array.from({ length: Math.max(1, item.hunks.length) }, (_, i) => `${n}/${i}`);
      const section = node("div", "");
      const controls = node("div", "hstack");
      const all = check(`${item.hunks.length} 处`, false, (on) => {
        for (const key of keys) on ? selected.add(key) : selected.delete(key);
        populate();
        sync();
      });
      const sync = () => {
        const amount = keys.filter((k) => selected.has(k)).length;
        all.input.checked = amount === keys.length;
        all.input.indeterminate = amount > 0 && amount < keys.length;
        refresh();
      };
      if (selectable) controls.append(all.wrapper);
      heading.append(caption, controls);
      group.append(heading, section);
      function populate() {
        section.replaceChildren();
        if (item.reason) section.append(node("p", "hint", item.reason));
        if (!item.hunks.length)
          section.append(
            node(
              "p",
              "hint",
              item.disk === null && options.action
                ? "空文件，将按所示路径恢复。"
                : "没有可比较的文本块",
            ),
          );
        let rendered = 0;
        const more = control("继续显示", () => render());
        function render() {
          more.remove();
          for (const h of item.hunks.slice(rendered, rendered + 50)) {
            const key = `${n}/${rendered++}`;
            const line = node("div", "hstack delta-label");
            if (selectable)
              line.append(
                check(`第 ${rendered} 块`, selected.has(key), (on) => {
                  on ? selected.add(key) : selected.delete(key);
                  sync();
                }).wrapper,
              );
            else line.append(node("span", "muted", `第 ${rendered} 块`));
            if (options.edit)
              line.append(
                control(
                  `到第 ${h.new + 1} 行编辑`,
                  () => {
                    box.close();
                    options.edit?.(h.new);
                  },
                  "edit",
                  false,
                  "push",
                ),
              );
            section.append(line, difference(h));
          }
          if (rendered < item.hunks.length) section.append(more);
        }
        render();
      }
      group.ontoggle = () => {
        if (group.open) populate();
        else section.replaceChildren();
      };
      group.open = rows.length <= 4 || n === 0;
      if (group.open) populate();
      pages.append(group);
      sync();
    }
  };
  tools.append(count, node("span", "push"), mode);
  if (selectable)
    tools.append(
      control("全选", () => {
        for (const k of allBlocks(rows)) selected.add(k);
        list();
      }),
      control("清空", () => {
        selected.clear();
        list();
      }),
    );
  if (options.conflict)
    footer.append(
      control("与未保存内容比较", () => {
        box.close();
        options.conflict?.();
      }),
    );
  if (options.edit)
    footer.append(
      control("手工编辑", () => {
        box.close();
        options.edit?.(rows[0]?.hunks[0]?.new ?? 0);
      }),
    );
  if (options.send)
    footer.append(
      control(
        "插入助手",
        () => {
          const picks = selections(rows, selected);
          const first =
              picks.length === 1 ? rows.find((row) => row.path === picks[0]?.path) : undefined,
            indices = picks[0]?.hunks;
          if (!first || !indices?.length) {
            count.textContent = "请在一个文件中选择要插入的块";
            return;
          }
          box.close();
          options.send?.(first, indices);
        },
        "send",
      ),
    );
  footer.append(control("取消", () => box.close()));
  if (options.action) footer.append(apply);
  list();
  refresh();
  content.append(node("p", "muted", options.message), tools, pages, footer);
  return new Promise((resolve) => {
    box.addEventListener("close", () => resolve(answer), { once: true });
    box.showModal();
    mode.focus();
  });
}
