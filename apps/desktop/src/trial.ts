import { invoke } from "@tauri-apps/api/core";
import { attachAssistant, send } from "./assistant.js";
import { type Change, changes } from "./diff.js";
import { button, choose, element, notice } from "./dom.js";
import type { Location } from "./links.js";
import { Reader } from "./reader.js";
import {
  type Files,
  handler,
  type Project,
  project,
  sensitive,
  validateSnapshot,
} from "./sample.js";
import { Sidebar } from "./sidebar.js";

async function read() {
  return validateSnapshot(await invoke<unknown>("trial_read"));
}

function trial(initial: Project, provider: "claude" | "codex") {
  let files = initial.files;
  let groups = changes(initial.files, files, initial.history);
  let revision = 0;
  let inserting = false;
  let missing = false;
  const reader = new Reader(updateActions);
  const sidebar = new Sidebar((path) => open(path), review);
  const panel = attachAssistant(provider, initial.root, () => files, jump, updateActions);

  function updateActions() {
    const disabled = inserting || missing || !panel.target || !reader.selection;
    button("reference").disabled = disabled;
    button("text").disabled = disabled;
  }

  function open(path: string, at?: { line: number; column: number }) {
    revision++;
    const content = files[path];
    if (typeof content !== "string") {
      notice("目标文件已移除，保留上次完整视图。");
      return;
    }
    if (!reader.open(path, content, at)) {
      notice("行列超出当前文件范围，保留上次完整视图。");
      return;
    }
    missing = false;
    sidebar.select(path);
    updateActions();
    notice(
      at
        ? `已定位 ${path}:${at.line} · ⌘⇧L 返回终端`
        : "选择代码后按 ⌘L 加入引用。未开启自动共享。",
    );
  }

  function review(item: Change) {
    revision++;
    reader.show(item, typeof files[item.path] === "string");
    sidebar.select(item.path, item);
    notice("只读对比 · 打开后出现的变化不代表由助手写入。");
  }

  function replace(next: Files) {
    files = next;
    groups = changes(initial.files, next, initial.history);
    missing = files[reader.path] !== reader.source;
    sidebar.render(files, groups);
    sidebar.select(reader.path, reader.review);
    updateActions();
  }

  async function refresh(
    view: "same" | "changes" | "jump",
    at?: { path: string; line: number; column: number },
  ) {
    const request = ++revision;
    let next: Files;
    try {
      next = await read();
    } catch {
      if (revision === request) notice("读取失败。请检查文件类型、大小与目录权限，已保留原画面。");
      return;
    }
    if (revision !== request) return;
    const current = view === "same" ? reader.review : undefined;
    replace(next);
    if (at) {
      open(at.path, at);
      return;
    }
    if (view === "changes" || current) {
      const all = [...groups.since, ...groups.existing];
      const item =
        all.find((entry) => entry.path === current?.path && entry.label === current.label) ??
        all[0];
      if (item) review(item);
    } else if (next[reader.path] === null) {
      notice("当前文件已删除，保留上次内容。可在改动中查看。");
    } else {
      open(reader.path);
      notice(`已读取最新磁盘内容。打开后变化的文件数为 ${groups.since.length}。`);
    }
  }

  function jump({ paths, line, column }: Location) {
    const go = (path: string) => void refresh("jump", { path, line, column });
    const [first] = paths;
    if (!first) return;
    if (paths.length === 1) go(first);
    else
      choose("请选择同名文件", `目标行 ${line}`, paths, (index) => {
        const path = paths[index];
        if (path) go(path);
      });
  }

  function insert(kind: "reference" | "text") {
    if (inserting || reader.review || missing) return;
    const target = panel.target;
    if (!target) {
      notice("请先启动助手，等 CLI 输入框就绪再插入。");
      return;
    }
    const selection = reader.selection;
    if (!selection) {
      panel.focus();
      return;
    }
    const path = reader.path;
    const serial = revision;
    const submit = async () => {
      inserting = true;
      updateActions();
      try {
        const next = await read();
        const active = reader.selection;
        if (
          serial !== revision ||
          reader.path !== path ||
          active?.text !== selection.text ||
          active.reference !== selection.reference ||
          next[path] !== reader.source
        ) {
          notice("文件或选区已变化，本次没有插入。请刷新并重新选择。");
          return;
        }
        await send(panel, selection[kind], target);
      } catch {
        notice("无法复核磁盘内容，本次没有插入。请刷新并重新选择。");
      } finally {
        inserting = false;
        updateActions();
      }
    };
    if (kind === "text" && sensitive(selection.text)) {
      choose("选区可能含敏感内容，仍要插入？", selection.text, ["只插入正文"], () => void submit());
    } else void submit();
  }

  button("treeTab").onclick = () =>
    open(
      files[reader.path] === null
        ? (Object.keys(files).find((p) => files[p] !== null) ?? reader.path)
        : reader.path,
    );
  button("changesTab").onclick = () => void refresh("changes");
  button("refresh").disabled = false;
  button("refresh").onclick = () => void refresh("same");
  button("back").onclick = () => {
    if (reader.review) open(reader.review.path);
  };
  button("reference").onclick = () => insert("reference");
  button("text").onclick = () => insert("text");
  window.addEventListener(
    "keydown",
    (event) => {
      if (
        !event.isTrusted ||
        event.isComposing ||
        event.keyCode === 229 ||
        !event.metaKey ||
        event.altKey ||
        event.ctrlKey ||
        event.key.toLowerCase() !== "l" ||
        document.querySelector("dialog[open]")
      )
        return;
      event.preventDefault();
      if (event.repeat) return;
      if (event.shiftKey) panel.focus();
      else insert("reference");
    },
    true,
  );
  window.addEventListener(
    "pagehide",
    () => {
      revision++;
      reader.dispose();
    },
    { once: true },
  );
  sidebar.render(files, groups);
  open(handler, { line: 52, column: 1 });
  notice("试选第 42–61 行。只有点击启动才会运行本机助手。");
}

async function boot() {
  const provider = await invoke<unknown>("requested");
  if (provider !== "claude" && provider !== "codex") throw new Error("cli.unknown");
  trial(project(await invoke<unknown>("trial_open")), provider);
}

void boot().catch(() => {
  element("summary").textContent = "无法载入样本";
  notice("请关闭窗口，从 Eddie 仓库重新运行 make trial。");
});
