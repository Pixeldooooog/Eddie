import { describe } from "../../../../contracts/commands/index.js";
import { type Document as Data, opened, recovery } from "../../../../contracts/documents/index.js";
import { number, string } from "../../../../contracts/files/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { node } from "../dom.js";
import { adopt, comparison, exportCopy } from "../editor/conflicts/index.js";
import type { Editor } from "../editor/index.js";
import { keyOf } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { ask, control, status } from "../shell/controls.js";

export type Summary = {
  id: string;
  root: string;
  path: string;
  at: number;
  documentVersion: number;
  size: number;
};
export const ok = (v: unknown): v is true => v === true;
export function summary(v: unknown): v is Summary {
  return (
    object(v) &&
    string(v.id) &&
    string(v.root) &&
    string(v.path) &&
    number(v.at) &&
    number(v.documentVersion) &&
    number(v.size)
  );
}
export const summaries = (v: unknown): v is Summary[] =>
  Array.isArray(v) && v.length <= 64 && v.every(summary);
export function list(root: Root) {
  return request("recovery", { action: "list", ticket: root.ticket }, summaries);
}
export async function browse(editor: Editor, root: Root) {
  const items = await list(root);
  editor.project.check(root.ticket);
  if (!items.length) {
    status("当前项目没有待处理的恢复记录");
    return;
  }
  picker(
    "未保存的恢复副本",
    items.map((row) => ({
      title: row.path,
      hint: new Date(row.at).toLocaleString(),
      choose: () => inspect(editor, root, row),
    })),
  );
}
export async function inspect(editor: Editor, root: Root, row: Summary) {
  const ticket = root.ticket;
  const { id, path } = row;
  const draft = await request("recovery", { action: "fetch", ticket, id }, recovery);
  if (
    draft.root !== ticket.root ||
    draft.id !== id ||
    draft.path !== path ||
    draft.documentVersion !== row.documentVersion
  )
    throw "command.stale";
  const target = { root, path, pin: true, focus: true };
  let disk: Data | undefined;
  let detail = "磁盘版本无法按原编码读取";
  try {
    const result = await request(
      "read",
      { location: { ticket, path }, mode: "readOnly", encoding: draft.format.encoding },
      opened,
    );
    if (result.kind === "text") disk = result.document;
  } catch (e) {
    detail = describe(e);
  }
  editor.project.check(ticket);
  const { box, content, actions } = comparison(path, [
    ["已确认的恢复副本", draft.text],
    ["当前磁盘", disk?.text ?? detail],
  ]);
  const changed = disk?.disk.stamp !== draft.disk.stamp || disk?.disk.digest !== draft.disk.digest;
  content.prepend(
    node(
      "p",
      changed ? "warning" : "secondary",
      `${new Date(row.at).toLocaleString()} · 版本 ${row.documentVersion} · ${changed ? "磁盘与基线不一致" : "磁盘与基线一致"}。最后确认之后的输入可能缺失。`,
    ),
  );
  actions.append(
    control("保留副本", () => box.close()),
    control("另存为 UTF-8", () =>
      exportCopy(draft.text, { ...draft.format, encoding: "utf8", bom: false }),
    ),
    control("保留磁盘并删除副本", async () => {
      if ((await ask("放弃恢复副本？", path, ["确认删除副本"])) !== 0) return;
      await request(
        "recovery",
        { action: "discard", ticket, id, version: row.documentVersion },
        ok,
      );
      box.close();
    }),
  );
  if (disk)
    actions.append(
      control(
        "恢复到编辑区",
        async () => {
          if (!disk || !box.open) return;
          if (!editor.project.rootFor(ticket)?.trusted && !(await editor.project.trust(root)))
            return;
          const before = editor.docs.get(keyOf(target));
          if (before?.dirty || before?.saving) throw "service.busy";
          await editor.open(target, false, { encoding: draft.format.encoding });
          const tab = editor.docs.get(keyOf(target));
          if (!tab || !editor.writable(tab) || tab.dirty || !box.open) throw "command.stale";
          if (
            changed &&
            (await ask("磁盘已变化", "恢复到独立编辑版本，磁盘保持原样。请在保存前合并。", [
              "恢复到编辑区",
            ])) !== 0
          )
            return;
          if (tab.dirty) throw "file.changed";
          const fresh = await adopt(editor, tab, disk, tab.model.version, draft.text);
          fresh.conflict = changed && fresh.dirty;
          editor.render();
          status("已恢复到编辑区。核对保存后可在恢复列表删除旧副本。");
          box.close();
          editor.view?.focus();
        },
        undefined,
        false,
        "primary",
      ),
    );
  box.showModal();
}
