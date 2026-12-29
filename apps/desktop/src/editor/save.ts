import { type Encoding, encodings, opened, saved } from "../../../../contracts/documents/index.js";
import { keyOf, type Open } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { ask, report, status } from "../shell/controls.js";
import { compare, exportCopy } from "./conflicts/index.js";
import type { DocumentTab } from "./document.js";
import type { Editor } from "./index.js";

async function encoding(editor: Editor, target: Open) {
  const current = editor.docs.get(keyOf(target));
  if (current?.dirty || current?.saving || current?.model.isComposing) {
    status("请先保存或另存本地修改，再重新打开");
    return;
  }
  const index = await ask("选择打开编码", target.path, Object.values(encodings));
  const value = Object.keys(encodings)[index] as Encoding | undefined;
  if (!value) return;
  const location = { ticket: target.root.ticket, path: target.path };
  const preview = await request("read", { location, mode: "readOnly", encoding: value }, opened);
  if (preview.kind !== "text") {
    status("无法无损解码为所选编码，保留原视图");
    return;
  }
  if (
    (await ask(`按 ${encodings[value]} 打开`, preview.document.text.slice(0, 1200), ["打开"])) !== 0
  )
    return;
  if (editor.docs.get(keyOf(target)) !== current) throw "command.stale";
  await editor.open({ ...target, focus: true }, false, { encoding: value, reload: true });
}
async function save(editor: Editor, tab: DocumentTab) {
  if (tab.saving || tab.model.isComposing) throw "service.busy";
  if (!editor.writable(tab) || !tab.lease) throw "workspace.untrusted";
  if (tab.conflict) {
    await compare(editor, tab);
    return false;
  }
  if (!tab.dirty) return true;
  let skipped = false;
  if (editor.prefs.value("editor.formatOnSave") === true) {
    const version = tab.model.version;
    if (editor.current === tab && editor.formatOnSave) {
      try {
        await editor.formatOnSave();
      } catch {
        if (tab.model.version !== version || editor.current !== tab) throw "command.stale";
        skipped = true;
      }
    } else skipped = true;
    if (
      editor.docs.get(tab.key) !== tab ||
      !tab.lease ||
      !editor.writable(tab) ||
      tab.conflict ||
      tab.saving ||
      tab.model.isComposing
    )
      throw "command.stale";
  }
  const snapshot = tab.model.beginSave();
  const edit = {
    location: tab.location,
    lease: tab.lease,
    disk: tab.disk,
    documentVersion: snapshot.version,
    format: tab.format,
    text: tab.model.raw(snapshot),
  };
  tab.saving = true;
  try {
    const data = await request("save", { edit }, saved);
    if (editor.docs.get(tab.key) !== tab || data.documentVersion !== snapshot.version)
      throw "command.stale";
    tab.disk = data.disk;
    tab.format = data.format;
    tab.model.accept(snapshot);
    tab.lastDirty = tab.dirty;
    tab.mark();
    for (const fn of editor.onSaved) fn(tab);
    status(
      tab.dirty
        ? "已保存上一版本，仍有新修改"
        : `已保存 ${tab.name}${skipped ? " · 无可用格式化结果，保留原文" : ""}`,
    );
    return true;
  } catch (e) {
    if (["file.changed", "file.missing", "save.incomplete"].includes(String(e)))
      tab.conflict = true;
    if (e === "command.invalid") {
      status("无法无损写回原编码，请另存 UTF-8 副本");
      return false;
    }
    throw e;
  } finally {
    tab.saving = false;
    editor.render();
  }
}

async function observe(editor: Editor, tab: DocumentTab) {
  const revision = tab.disk;
  const current = () =>
    editor.docs.get(tab.key) === tab && !tab.saving && !tab.conflict && tab.disk === revision;
  if (!current() || tab.model.isComposing) return;
  try {
    const stamp = await request(
      "stamp",
      { location: tab.location },
      (v): v is string => typeof v === "string",
    );
    if (!current() || stamp === revision.stamp) return;
    if (!tab.dirty && !tab.model.isComposing) {
      const read = await request(
        "read",
        { location: tab.location, mode: "readOnly", encoding: tab.format.encoding },
        opened,
      );
      if (!current()) return;
      if (read.kind === "text" && !tab.dirty && !tab.model.isComposing) {
        await editor.open(tab.target, false, { encoding: tab.format.encoding, reload: true });
        if (!current()) return;
      }
    }
  } catch (e) {
    if (e === "service.busy" || e === "workspace.expired") return;
    if (!current()) return;
  }
  tab.conflict = true;
  status(`${tab.name} 在磁盘上有变化，请比较`);
  editor.render();
}
export function saving(editor: Editor) {
  const { shell } = editor.explorer;
  editor.save = (tab) => save(editor, tab);
  editor.showConflict = (tab) => compare(editor, tab);
  editor.reopenEncoding = (tab) => encoding(editor, tab.target);
  const previous = editor.special;
  editor.special = (target, info) =>
    info.kind === "encoding" ? encoding(editor, target) : previous(target, info);
  const command = (id: string, title: string, run: (tab: DocumentTab) => unknown, key?: string) => {
    shell.add({
      id,
      title,
      ...(key ? { key } : {}),
      group: "文件",
      enabled: () => !!editor.current,
      run: () => editor.current && run(editor.current),
    });
  };
  command("file.save", "保存文件", (tab) => save(editor, tab), "⌘S");
  command(
    "file.saveAs",
    "另存副本",
    async (tab) => {
      const raw = tab.model.raw();
      const fmt = tab.format;
      if (fmt.encoding === "utf8") return exportCopy(raw, fmt);
      const choice = await ask("另存副本", "仅创建新文件，保留原标签及其修改", [
        encodings[fmt.encoding],
        "UTF-8",
      ]);
      if (choice >= 0)
        return exportCopy(raw, choice === 0 ? fmt : { ...fmt, bom: false, encoding: "utf8" });
    },
    "⇧⌘S",
  );
  command("file.compare", "与磁盘比较", (tab) => compare(editor, tab));
  command("file.encoding", "以指定编码重开", (tab) => encoding(editor, tab.target));
  let cursor = 0,
    busy = false;
  const check = async () => {
    if (busy || document.hidden || !editor.docs.size || document.querySelector("dialog[open]"))
      return;
    busy = true;
    try {
      const list = [...editor.docs.values()];
      const selected = new Set(editor.current ? [editor.current] : []);
      for (let i = 0; i < Math.min(5, list.length); i++) {
        const tab = list[cursor++ % list.length];
        if (tab) selected.add(tab);
      }
      for (const tab of selected) await observe(editor, tab);
    } finally {
      busy = false;
    }
  };
  const refresh = () => void check().catch(report);
  const timer = setInterval(refresh, 1500);
  window.addEventListener("focus", refresh);
  window.addEventListener(
    "pagehide",
    () => {
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
    },
    { once: true },
  );
}
