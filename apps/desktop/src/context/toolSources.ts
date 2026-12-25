import type { Comparison } from "../../../../contracts/changes/index.js";
import type { Diagnostic } from "../../../../contracts/languages/index.js";
import type { Payload } from "../../../../contracts/panels/index.js";
import type { Commit } from "../../../../contracts/tools/index.js";
import type { Root } from "../../../../contracts/workspace/index.js";
import type { Changes } from "../changes/index.js";
import type { GitTools } from "../git/index.js";
import type { Problems } from "../intelligence/diagnostics.js";
import { act, control, status } from "../shell/controls.js";
import type { Shells } from "../terminal/shells.js";
import type { Context } from "./index.js";

type Tool = "commit" | "terminal" | "diff" | "diagnostic";
export function snippet(source: Tool, text: string): Payload {
  if (!text.trim()) throw "command.invalid";
  return { source, text, references: [] };
}
export function summary(commit: Commit) {
  return snippet("commit", `${commit.hash} ${commit.subject}`);
}
export function diagnostic(d: Diagnostic) {
  const { path, start } = d.target;
  return snippet("diagnostic", `${path}:${start.line + 1}:${start.utf16 + 1} ${d.message}`);
}
function lines(prefix: string, body: string) {
  if (!body) return [];
  return body
    .replace(/\r\n?/g, "\n")
    .replace(/\n$/, "")
    .split("\n")
    .map((line) => prefix + line);
}
export function selectedBlocks(item: Comparison, picks: number[]) {
  if (!picks.length || new Set(picks).size !== picks.length) throw "command.invalid";
  const text = [item.path];
  for (const i of picks) {
    const h = item.hunks[i];
    if (!Number.isInteger(i) || !h) throw "command.invalid";
    text.push(
      `@@ -${h.old + 1} +${h.new + 1} @@`,
      ...lines("-", h.removed),
      ...lines("+", h.added),
    );
  }
  return snippet("diff", text.join("\n"));
}
function selectedText(body: HTMLElement) {
  const s = document.getSelection();
  if (
    s?.rangeCount !== 1 ||
    s.isCollapsed ||
    !body.contains(s.anchorNode) ||
    !body.contains(s.focusNode)
  )
    return "";
  return s.toString();
}
export function toolSources(
  context: Context,
  changes: Changes,
  git: GitTools,
  problems: Problems,
  shells: Shells,
) {
  const sendPatch = (root: Root, body: HTMLElement, box: HTMLDialogElement) => {
    const button = control(
      "插入选中差异",
      () => {
        const text = selectedText(body);
        if (!text.trim()) return status("请先在差异区选取文字");
        box.close();
        return context.send(root, snippet("diff", text));
      },
      "send",
    );
    button.onmousedown = (e) => e.preventDefault();
    return button;
  };
  git.git.patch = sendPatch;
  git.history.patch = sendPatch;
  git.history.send = (repo, commit) => context.send(repo.root, summary(commit));
  changes.send = (root, item, indices) =>
    act(() => context.send(root, selectedBlocks(item, indices)));
  problems.action = (tab, item) =>
    control(
      "插入这一条诊断",
      () => {
        const valid = () => problems.current(tab, item);
        if (!valid()) throw "command.stale";
        return context.send(tab.target.root, diagnostic(item), valid);
      },
      "send",
      true,
    );
  shells.send = (s) => {
    const text = s.view.term.getSelection();
    if (!text.trim()) return status("请先在终端选取一段输出");
    return context.send(
      s.root,
      snippet("terminal", text),
      () =>
        shells.sessions.includes(s) && shells.active === s && s.view.term.getSelection() === text,
    );
  };
}
