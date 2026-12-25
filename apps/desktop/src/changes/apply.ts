import {
  type Binding,
  type Intent,
  type Preview,
  phases,
  preview,
  type Receipt,
  receipt,
} from "../../../../contracts/changes/index.js";
import { opened, type Revision } from "../../../../contracts/documents/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import { picker } from "../commands/palette.js";
import { node } from "../dom.js";
import type { DocumentTab } from "../editor/document.js";
import type { Editor } from "../editor/index.js";
import { keyOf } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { act, control, dialog, status } from "../shell/controls.js";
import { inspectBlocks } from "./blocks.js";
import { call, ok, type PickBlocks, response } from "./protocol.js";

type Watched = { tab: DocumentTab; binding: Binding };
const same = (a: Revision, b: Revision) =>
  a.id === b.id && a.stamp === b.stamp && a.digest === b.digest;
export function canSync(tab: DocumentTab, version: number) {
  return !tab.dirty && !tab.model.isComposing && !tab.conflict && tab.model.version === version;
}
async function refresh(editor: Editor, watch: Watched, saved: Revision) {
  const { tab, binding } = watch;
  if (editor.docs.get(tab.key) !== tab) return;
  try {
    const data = await request(
      "read",
      { location: tab.location, mode: "readOnly", encoding: tab.format.encoding },
      opened,
    );
    if (editor.docs.get(tab.key) !== tab) return;
    if (
      data.kind !== "text" ||
      !same(data.document.disk, saved) ||
      !canSync(tab, binding.version)
    ) {
      tab.conflict = true;
      return;
    }
    tab.saving = false;
    tab.disk = saved;
    tab.format = data.document.format;
    tab.model.restoreText(data.document.text);
    if (tab.model.raw() !== data.document.text) {
      tab.conflict = true;
      return;
    }
    tab.model.accept(tab.model.beginSave());
    tab.lastDirty = tab.dirty;
    tab.mark(true);
    for (const fn of editor.onSaved) fn(tab);
  } catch {
    tab.conflict = true;
  }
}

export class Batches {
  private active = false;
  readonly changed = new Set<() => void>();
  constructor(readonly editor: Editor) {
    editor.project.before(async () => {
      if (this.active) throw "service.busy";
      return true;
    });
  }
  async intents(root: Root, intents: Intent[], title: string) {
    const plan = await call(root, { action: "preview", intents }, preview);
    return this.review(root, plan, title);
  }
  async review(root: Root, plan: Preview, title: string, verify?: () => void) {
    let consumed = false;
    const { editor } = this;
    const versions = new Map(
      plan.items.map((row) => {
        const tab = editor.docs.get(keyOf({ path: row.path, root }));
        return [row.path, { tab, version: tab?.model.version }] as const;
      }),
    );
    try {
      editor.project.check(root.ticket);
      verify?.();
      const picks = await inspectBlocks(plan.items, {
        title,
        action: "写入所选",
        message: `${root.name} · 只写入勾选的改动。写入前核对全部文件，遇到冲突即停止。记录在本机保存。`,
      });
      if (!picks.length) return;
      verify?.();
      if (this.active || editor.project.busy) throw "service.busy";
      const watched: Watched[] = [];
      for (const { path } of picks) {
        const initial = versions.get(path);
        const tab = editor.docs.get(keyOf({ root, path }));
        const disk = plan.items.find((i) => i.path === path)?.disk;
        if (tab !== initial?.tab) throw "command.stale";
        if (!tab) continue;
        const version = initial?.version;
        if (
          !tab.lease ||
          !editor.writable(tab) ||
          version === undefined ||
          !canSync(tab, version) ||
          tab.saving ||
          !disk ||
          !same(tab.disk, disk)
        ) {
          if (!tab.saving && !tab.model.isComposing) act(() => editor.showConflict?.(tab));
          throw "change.conflict";
        }
        watched.push({ tab, binding: { path, lease: tab.lease, version } });
      }
      consumed = true;
      const result = await this.commit(root, plan.id, watched, picks);
      const uncertain = watched.some((w) => w.tab.conflict);
      status(
        result.complete && !uncertain
          ? `已写入 ${result.entries.length} 个文件 · 可在「改动」中撤销`
          : "请核对操作记录与本地内容",
      );
      if (!result.complete || uncertain) this.details(root, result);
      return result;
    } finally {
      if (!consumed) void call(root, { action: "cancel", id: plan.id }, ok).catch(() => {});
    }
  }
  private async commit(root: Root, id: string, watched: Watched[], picks: PickBlocks[]) {
    this.active = true;
    const { editor } = this;
    try {
      for (const w of watched) w.tab.saving = true;
      await Promise.all(watched.map((w) => w.tab.syncVersion()));
      editor.project.check(root.ticket);
      if (
        watched.some(
          (w) => editor.docs.get(w.tab.key) !== w.tab || !canSync(w.tab, w.binding.version),
        )
      )
        throw "change.conflict";
      const { receipt: result } = await call(
        root,
        { action: "apply", id, bindings: watched.map((w) => w.binding), picks },
        response,
      );
      for (const w of watched) {
        const state = result.entries.find((e) => e.path === w.binding.path);
        if (state?.saved) await refresh(editor, w, state.saved);
        else if (!state || !["pending", "failed"].includes(state.phase)) w.tab.conflict = true;
      }
      return result;
    } catch (e) {
      if (e === "change.conflict" || e === "file.changed") {
        for (const w of watched) {
          const stamp = await request(
            "stamp",
            { location: w.tab.location },
            (v): v is string => typeof v === "string",
          ).catch(() => null);
          if (stamp !== w.tab.disk.stamp) w.tab.conflict = true;
        }
      }
      void call(root, { action: "cancel", id }, ok).catch(() => {});
      throw e;
    } finally {
      for (const w of watched) {
        w.tab.saving = false;
        if (w.tab.dirty) for (const fn of editor.onCommit) fn(w.tab);
      }
      this.active = false;
      editor.render();
      for (const fn of this.changed) act(fn);
    }
  }
  async history(root: Root) {
    const list = await call(
      root,
      { action: "history" },
      (v): v is Receipt[] => Array.isArray(v) && v.length <= 128 && v.every(receipt),
    );
    this.editor.project.check(root.ticket);
    if (!list.length) {
      status("此项目暂无批量操作");
      return;
    }
    picker(
      "本地操作记录",
      list.map((r) => ({
        title: `${new Date(r.at).toLocaleString()} · ${r.entries.length} 个文件`,
        hint: r.complete ? "已完成" : "请逐项核对",
        keywords: r.entries.map((e) => e.path).join(" "),
        choose: () => this.details(root, r),
      })),
    );
  }
  details(root: Root, r: Receipt) {
    const { box, content } = dialog(
      r.complete ? "操作记录" : "操作未完成 · 逐项核对",
      "receipt-sheet",
    );
    const chosen = new Set<string>();
    const action = control("预览撤销", async () => {
      this.editor.project.check(root.ticket);
      const plan = await call(root, { action: "undo", id: r.id, paths: [...chosen] }, preview);
      box.close();
      await this.review(root, plan, "撤销已写入的改动");
    });
    action.disabled = true;
    content.append(
      node(
        "p",
        "muted",
        `${root.name} · ${new Date(r.at).toLocaleString()}。未执行项不会自动继续。只恢复有前像且之后未改变的文件。`,
      ),
    );
    for (const item of r.entries) {
      const row = node("div", "hstack");
      const boxCheck = node("input", "");
      boxCheck.type = "checkbox";
      boxCheck.setAttribute("aria-label", `选择撤销 ${item.path}`);
      boxCheck.disabled = !(item.phase === "applied" || item.phase === "reverted");
      boxCheck.onchange = () => {
        if (boxCheck.checked) chosen.add(item.path);
        else chosen.delete(item.path);
        action.disabled = !chosen.size;
      };
      row.append(
        boxCheck,
        control(item.path, () => {
          box.close();
          return this.editor.open({ root, path: item.path, pin: true });
        }),
        node("span", "push", phases[item.phase]),
      );
      content.append(row);
    }
    content.append(action);
    box.showModal();
  }
}
