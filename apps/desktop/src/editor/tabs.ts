import { encodings, endings } from "../../../../contracts/documents/index.js";
import { element, node } from "../dom.js";
import { fileBadge } from "../explorer/row.js";
import { request } from "../ipc.js";
import { labels } from "../languages/detect.js";
import { act, control } from "../shell/controls.js";
import type { Editor } from "./index.js";
import { positionAt } from "./model.js";

export function renderTabs(editor: Editor) {
  const bar = element("tabs");
  bar.replaceChildren();
  const pane = editor.active;
  const doc = pane.current;
  if (!doc) return;
  const buttons = node("div", "hstack tab-actions");
  buttons.append(
    control("后退", () => editor.navigate(true), "back", true),
    control("前进", () => editor.navigate(false), "forward", true),
  );
  const list = node("div", "tab-list");
  const names = new Set(pane.tabs.map((t) => t.name));
  for (const tab of pane.tabs) {
    const item = node("div", "document-tab");
    item.classList.toggle("selected", tab === doc);
    const label = names.size === pane.tabs.length ? tab.name : tab.target.path;
    const button = control(label, () => editor.open({ ...tab.target, focus: true }));
    button.prepend(fileBadge(tab.name));
    if (tab === pane.preview) button.classList.add("preview");
    button.title = `${tab.target.root.name}/${tab.target.path}`;
    button.ondblclick = () => editor.pin(tab);
    if (tab.dirty) button.append(node("span", "dirty", "●"));
    if (tab.conflict) button.append(node("span", "warning", "!"));
    item.onauxclick = (e) => {
      if (e.button === 1) act(() => editor.close(tab));
    };
    item.append(
      button,
      control(`关闭 ${tab.name}`, () => editor.close(tab), "close", true),
    );
    list.append(item);
  }
  const tools = node("div", "hstack tab-actions");
  if (doc.unprotected)
    tools.append(control("恢复未确认 · 重试", () => editor.explorer.shell.run("file.retryBackup")));
  if (doc.conflict) tools.append(control("比较", () => editor.showConflict?.(doc)));
  if (pane.preview === doc) tools.append(control("固定标签", () => editor.pin(doc), "pin", true));
  if (!editor.writable(doc))
    tools.append(
      control(
        doc.owner ? "另一个窗口" : "只读",
        () =>
          doc.owner
            ? request("focusWindow", { owner: doc.owner }, (v): v is true => v === true)
            : editor.project.trust(editor.project.rootFor(doc.location.ticket)),
        "shield",
      ),
    );
  tools.append(
    control(editor.panes.length === 2 ? "合并分屏" : "分屏", () => editor.split(), "split", true),
  );
  bar.append(buttons, list, tools);
  list.querySelector(".selected")?.scrollIntoView({ block: "nearest", inline: "nearest" });
}
export function renderPosition(editor: Editor) {
  const display = element("document-info");
  const { view, current } = editor;
  if (!view || !current) {
    display.replaceChildren();
    return;
  }
  const range = view.state.selection.main;
  const pos = positionAt(view.state.doc, range.head);
  const count = range.empty ? "" : ` · 选中 ${range.to - range.from}`;
  display.replaceChildren(
    node("span", "truncate", `${pos.line + 1}:${pos.utf16 + 1}${count}`),
    control(labels[current.language], () => editor.chooseLanguage?.(current)),
    node("span", "secondary", endings[current.format.ending]),
    control(`${encodings[current.format.encoding]}${current.format.bom ? " BOM" : ""}`, () =>
      editor.reopenEncoding?.(current),
    ),
  );
}
