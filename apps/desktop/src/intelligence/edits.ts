import { type Hunk, hunks, type Preview, preview } from "../../../../contracts/changes/index.js";
import { type Revision, revision } from "../../../../contracts/documents/index.js";
import { number, string } from "../../../../contracts/files/index.js";
import { capabilities } from "../../../../contracts/languages/index.js";
import { object } from "../../../../contracts/workspace/index.js";
import type { Batches } from "../changes/apply.js";
import { inspectBlocks } from "../changes/blocks.js";
import { combine } from "../changes/merge.js";
import { picker } from "../commands/palette.js";
import { span } from "../editor/document.js";
import { keyOf } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { query, status } from "../shell/controls.js";
import type { Intelligence } from "./index.js";
import { lsp } from "./session.js";

type Action = "rename" | "formatting" | "codeAction";
type Check = { path: string; version: number; stamp: string };
type Result =
  | { kind: "none" }
  | { kind: "buffer"; path: string; disk: Revision; hunks: Hunk[] }
  | { kind: "review"; plan: Preview; checked: Check[] }
  | { kind: "options"; items: { id: string; title: string }[]; skipped: number };
type Proposal = { generation: number; version: number; result: Result };
export function proposal(v: unknown): v is Proposal {
  if (!object(v) || !number(v.generation) || !number(v.version) || !object(v.result)) return false;
  const r = v.result;
  switch (r.kind) {
    case "none":
      return true;
    case "buffer":
      return string(r.path) && revision(r.disk) && hunks(r.hunks);
    case "review":
      return (
        preview(r.plan) &&
        Array.isArray(r.checked) &&
        r.checked.length <= 200 &&
        r.checked.every((x) => object(x) && string(x.path) && number(x.version) && string(x.stamp))
      );
    case "options":
      return (
        number(r.skipped) &&
        Array.isArray(r.items) &&
        r.items.length <= 64 &&
        r.items.every(
          (x) => object(x) && string(x.title) && string(x.id) && /^[a-f0-9]{64}$/.test(x.id),
        )
      );
    default:
      return false;
  }
}

export function semanticEdits(intelligence: Intelligence, batches: Batches) {
  const { editor, services } = intelligence;
  const run = async (capability: Action, onSave = false) => {
    const tab = editor.current,
      view = editor.view;
    if (!tab || !view || tab.model.isComposing) return;
    const { root, path } = tab.target;
    const version = tab.model.version;
    const before = tab.disk.stamp;
    const current = view.state.selection.main;
    const range = span(tab.model.doc, current.from, current.to);
    const verify = () => {
      editor.project.check(root.ticket);
      if (
        editor.current !== tab ||
        editor.view !== view ||
        version !== tab.model.version ||
        tab.model.isComposing ||
        !editor.writable(tab) ||
        before !== tab.disk.stamp ||
        tab.saving ||
        tab.conflict
      )
        throw "change.conflict";
    };
    const link = onSave ? services.get(tab) : await services.connect(tab);
    if (!link || (onSave && !link.lease.capabilities.includes("formatting")))
      throw "service.unavailable";
    verify();
    let newName: string | null = null;
    if (capability === "rename") {
      const word = view.state.wordAt(current.head);
      newName = await query(
        "重命名符号",
        word ? view.state.sliceDoc(word.from, word.to) : "",
        "输入新名称后查看受影响的文件。",
        "预览",
      );
      if (!newName.trim()) throw "command.invalid";
    }
    const title = `${link.lease.server} · ${capabilities[capability]}`;
    const submit = async (choice: string | null): Promise<void> => {
      verify();
      if (services.get(tab) !== link) throw "command.stale";
      const result = await services.use(tab, capability, async (currentLink) => {
        if (link !== currentLink) throw "command.stale";
        const body = await lsp(
          link.ticket,
          {
            action: "edits",
            lease: link.lease,
            query: {
              capability,
              path,
              version,
              span: range,
              tabSize: view.state.tabSize,
              newName,
              choice,
            },
          },
          proposal,
        );
        if (body.version !== version || body.generation !== link.lease.generation)
          throw "command.stale";
        return body.result;
      });
      if (onSave && result.kind !== "buffer" && result.kind !== "none") throw "command.invalid";
      if (result.kind === "review") {
        const checked = () => {
          verify();
          if (services.get(tab) !== link) throw "command.stale";
          for (const check of result.checked) {
            const doc = editor.docs.get(keyOf({ root, path: check.path }));
            if (
              !doc ||
              doc.model.version !== check.version ||
              doc.disk.stamp !== check.stamp ||
              doc.dirty ||
              doc.conflict ||
              doc.model.isComposing
            )
              throw "change.conflict";
          }
        };
        await batches.review(root, result.plan, title, checked);
        return;
      }
      verify();
      if (result.kind === "options") {
        const note = result.skipped ? ` · 已排除 ${result.skipped} 个不可用或含命令的动作` : "";
        if (!result.items.length) {
          status(`没有可审查的修改${note}`);
          return;
        }
        picker(
          title + note,
          result.items.map((row) => ({ title: row.title, choose: () => submit(row.id) })),
        );
        return;
      }
      if (result.kind === "none" || !result.hunks.length) {
        status("没有需要修改的内容");
        return;
      }
      if (
        path !== result.path ||
        result.disk.stamp !== before ||
        tab.disk.digest !== result.disk.digest
      )
        throw "file.changed";
      if (onSave) {
        if (services.get(tab) !== link) throw "command.stale";
        tab.model.restoreText(
          combine(
            tab.model.raw(),
            result.hunks,
            result.hunks.map((_, i) => i),
          ),
        );
        return;
      }
      const [pick] = await inspectBlocks(
        [
          {
            path,
            parent: "",
            disk: result.disk,
            hunks: result.hunks,
            reversible: true,
            reason: null,
          },
        ],
        {
          title,
          action: "应用到编辑区",
          message: `${path} · 只修改编辑区里勾选的内容，保留撤销。请在检查后自行保存。`,
        },
      );
      if (!pick) return;
      const stamp = await request("stamp", { location: tab.location }, string);
      verify();
      if (stamp !== before || services.get(tab) !== link) throw "file.changed";
      tab.model.restoreText(combine(tab.model.raw(), result.hunks, pick.hunks));
      view.focus();
      status("已应用到编辑区 · ⌘Z 撤销 · ⌘S 保存");
    };
    return submit(null);
  };
  editor.formatOnSave = () => run("formatting", true);
  for (const [capability, key] of [
    ["formatting", "⌥⇧F"],
    ["rename", "F2"],
    ["codeAction", "⌘."],
  ] as const) {
    const execute = () => run(capability);
    intelligence.extra.set(capability, execute);
    editor.explorer.shell.add({
      id: `language.${capability}`,
      group: "语言",
      scope: "editor",
      title: capabilities[capability],
      keywords: `LSP ${capability}`,
      key,
      enabled: () => !!editor.current,
      run: execute,
    });
  }
}
