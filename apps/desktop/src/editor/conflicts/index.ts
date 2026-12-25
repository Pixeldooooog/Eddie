import { describe } from "../../../../../contracts/commands/index.js";
import {
  type Document as Data,
  type Format,
  opened,
} from "../../../../../contracts/documents/index.js";
import { merge } from "../../changes/merge.js";
import { node } from "../../dom.js";
import { request } from "../../ipc.js";
import { ask, control, dialog, status } from "../../shell/controls.js";
import { DocumentTab, release } from "../document.js";
import type { Editor } from "../index.js";

export async function exportCopy(text: string, format: Format) {
  try {
    await request("exportCopy", { text, format }, (x): x is true => x === true);
    status("已另存副本，原标签保持不变");
  } catch (e) {
    if (e === "file.changed") status("仅能另存到新文件，请换一个名字");
    else throw e;
  }
}

export function comparison(title: string, columns: [string, string][]) {
  const { box, content } = dialog(title, "comparison");
  const grid = node("div", "compare-grid");
  for (const [label, text] of columns) {
    const section = node("section", "");
    const data = node("pre", "", text);
    data.tabIndex = 0;
    data.setAttribute("aria-label", label);
    section.append(node("h3", "", label), data);
    grid.append(section);
  }
  const actions = node("div", "choices");
  content.append(grid, actions);
  return { box, actions, content };
}

// Re-read under a writer lease after the user has inspected this exact revision.
export async function adopt(
  editor: Editor,
  tab: DocumentTab,
  expected: Data,
  version: number,
  merge?: string,
) {
  const valid = () =>
    editor.docs.get(tab.key) === tab &&
    tab.model.version === version &&
    !tab.model.isComposing &&
    !tab.saving;
  if (!valid() || !editor.writable(tab)) throw "command.stale";
  const loaded = await request(
    "read",
    { location: tab.location, mode: "pinned", encoding: expected.format.encoding },
    opened,
  );
  if (loaded.kind !== "text") throw "file.changed";
  const doc = loaded.document;
  if (
    !doc.lease ||
    doc.lease !== tab.lease ||
    !valid() ||
    doc.disk.stamp !== expected.disk.stamp ||
    doc.disk.digest !== expected.disk.digest
  ) {
    if (doc.lease) await release(tab.target, doc.lease);
    throw "file.changed";
  }
  const fresh = new DocumentTab(tab.target, doc, merge !== undefined);
  editor.replace(tab, fresh);
  if (merge !== undefined && merge !== doc.text) fresh.model.restoreText(merge);
  return fresh;
}

export async function compare(editor: Editor, tab: DocumentTab) {
  const version = tab.model.version;
  const local = tab.model.raw();
  let disk: Data | undefined;
  let detail = "磁盘文件不能按当前编码读取";
  try {
    const read = await request(
      "read",
      { location: tab.location, mode: "readOnly", encoding: tab.format.encoding },
      opened,
    );
    if (read.kind === "text") disk = read.document;
  } catch (e) {
    detail = describe(e);
  }
  if (editor.docs.get(tab.key) !== tab || tab.model.version !== version) throw "command.stale";
  const { box, actions } = comparison(tab.target.path, [
    ["上次载入或保存", tab.model.savedText()],
    ["本地编辑", local],
    ["当前磁盘", disk?.text ?? detail],
  ]);
  actions.append(
    control("保留本地，稍后处理", () => box.close()),
    control("另存本地副本", () => exportCopy(local, tab.format)),
  );
  if (disk && editor.writable(tab)) {
    const apply = async (keep: boolean) => {
      const choice = await ask(
        keep ? "以当前磁盘为新基线？" : "放弃本地修改？",
        keep
          ? "本地文本将作为未保存修改保留。请手工合并后再保存。"
          : "将把标签替换为刚才比较的磁盘版本。",
        [keep ? "保留并手工合并" : "采用磁盘版本"],
      );
      if (choice !== 0 || !disk || !box.open) return;
      await adopt(editor, tab, disk, version, keep ? local : undefined);
      box.close();
      editor.view?.focus();
    };
    actions.append(
      control("逐块合并", async () => {
        if (!disk || !box.open) return;
        const merged = await merge(tab, disk, local);
        if (merged === undefined || !box.open) return;
        await adopt(editor, tab, disk, version, merged);
        box.close();
        editor.view?.focus();
      }),
      control("手工合并", () => apply(true)),
      control("采用磁盘版本", () => apply(false)),
    );
  }
  box.showModal();
}
