import { describe } from "../../../../contracts/commands/index.js";
import { element } from "../dom.js";
import type { DocumentTab } from "../editor/document.js";
import type { Editor } from "../editor/index.js";
import { request } from "../ipc.js";
import { act, control, report, status } from "../shell/controls.js";
import { browse, list, ok, summary } from "./browse.js";
import { center } from "./center.js";
import { Checkpoints } from "./queue.js";

export function recovery(editor: Editor) {
  center(editor);
  const {
    project,
    explorer: { shell },
  } = editor;
  const queues = new Map<DocumentTab, Checkpoints>();
  const discarded = new Set<DocumentTab>();
  const pending = new Set<DocumentTab>();
  const clear = async (tab: DocumentTab) => {
    if (!pending.has(tab)) return;
    await request(
      "recovery",
      {
        action: "clear",
        ticket: tab.location.ticket,
        lease: tab.lease,
        version: tab.model.version,
      },
      ok,
    );
    pending.delete(tab);
  };
  const queue = (tab: DocumentTab) => {
    let q = queues.get(tab);
    if (q) return q;
    q = new Checkpoints(
      async () => {
        if (editor.docs.get(tab.key) !== tab || tab.model.isComposing || tab.saving)
          throw "service.busy";
        if (discarded.has(tab)) return;
        if (!tab.dirty) {
          await clear(tab);
        } else {
          const point = tab.model.checkpoint();
          const edit = {
            location: tab.location,
            lease: tab.lease,
            disk: tab.disk,
            format: tab.format,
            documentVersion: point.version,
            text: tab.model.raw(point),
          };
          pending.add(tab);
          const ack = await request("recovery", { action: "checkpoint", edit }, summary);
          if (
            ack.documentVersion !== point.version ||
            ack.root !== tab.location.ticket.root ||
            ack.path !== tab.location.path
          )
            throw "command.stale";
        }
        if (tab.unprotected) {
          tab.unprotected = false;
          editor.render();
        }
      },
      (e) => {
        if (editor.docs.get(tab.key) !== tab) return;
        tab.unprotected = true;
        status(`${tab.name} · 恢复记录未确认，${describe(e)}。请保存、重试或另存。`);
        editor.render();
      },
    );
    queues.set(tab, q);
    return q;
  };
  editor.onCommit.add((tab) => {
    discarded.delete(tab);
    queue(tab).schedule(!tab.dirty);
  });
  editor.onSaved.add((tab) => queue(tab).schedule(true));
  editor.onClose.add((tab) => {
    queues.get(tab)?.stop();
    queues.delete(tab);
    discarded.delete(tab);
    pending.delete(tab);
  });
  editor.beforeDiscard.add(async (tab) => {
    const version = tab.model.version;
    discarded.add(tab);
    try {
      await queues
        .get(tab)
        ?.flush()
        .catch(() => {});
      if (tab.model.version !== version) throw "command.stale";
      if (project.busy && tab.lease && pending.has(tab)) {
        project.discard.push({ lease: tab.lease, version });
      } else await clear(tab);
    } catch (e) {
      discarded.delete(tab);
      if (tab.dirty) queue(tab).schedule(true);
      throw e;
    }
  });
  project.onCancel.add(() => {
    for (const tab of discarded) if (tab.dirty) queue(tab).schedule(true);
    discarded.clear();
  });
  const flush = async () => {
    for (const [tab, q] of queues) {
      if (tab.model.isComposing) continue;
      if (tab.dirty && !discarded.has(tab) && tab.unprotected) q.schedule(true);
      await q.flush().catch(() => {});
    }
  };
  editor.beforeGuard.add(flush);
  window.addEventListener("blur", () => void flush());
  let closing = false;
  window.addEventListener("eddie-close-request", () =>
    act(async () => {
      if (closing || project.busy || document.querySelector("dialog[open]")) return;
      closing = true;
      try {
        if (await project.allow("exit")) {
          await flush();
          await request("finishWindow", undefined, ok);
        }
      } finally {
        project.cancel();
        closing = false;
      }
    }),
  );
  shell.add({
    id: "file.newWindow",
    title: "新建窗口",
    group: "文件",
    key: "⇧⌘N",
    run: () => request("newWindow", undefined, ok),
  });
  shell.add({
    id: "file.recovery",
    title: "本项目的未保存副本",
    group: "文件",
    enabled: () => !!project.root,
    run: () => project.root && browse(editor, project.root),
  });
  shell.add({
    id: "file.retryBackup",
    title: "重试恢复记录",
    group: "文件",
    enabled: () => !!editor.current?.dirty,
    run: () => {
      if (editor.current) queue(editor.current).schedule(true);
    },
  });
  const button = control("恢复副本", () => shell.run("file.recovery"));
  element("layout-tools").prepend(button);
  button.hidden = true;
  const refresh = async () => {
    button.hidden = true;
    const root = project.root;
    if (!root) return;
    const rows = await list(root);
    if (project.root !== root) return;
    button.hidden = !rows.length;
    if (rows.length) button.textContent = `恢复副本 · ${rows.length}`;
  };
  project.watch(() => refresh().catch(report));
  refresh().catch(report);
}
