import type { Opened } from "../../../../contracts/documents/index.js";
import { number, string } from "../../../../contracts/files/index.js";
import { object } from "../../../../contracts/workspace/index.js";
import { element, node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import type { Open } from "../explorer/branches.js";
import { request } from "../ipc.js";
import { act, ask, control, query, status } from "../shell/controls.js";

type Part =
  | { kind: "page"; start: number; end: number; hex: boolean; text: string }
  | { kind: "cursor"; start: number; remaining: number };
export function part(raw: unknown): raw is Part {
  return (
    object(raw) &&
    number(raw.start) &&
    (raw.kind === "page"
      ? number(raw.end) &&
        raw.end >= raw.start &&
        raw.end - raw.start <= 65536 &&
        typeof raw.hex === "boolean" &&
        string(raw.text) &&
        raw.text.length <= 65536
      : raw.kind === "cursor" && number(raw.remaining))
  );
}
type Info = Extract<Opened, { kind: "binary" | "large" }>;
export function largeFiles(editor: Editor) {
  const fallback = editor.special;
  editor.special = (target, info) =>
    info.kind === "encoding" ? fallback(target, info) : show(editor, target, info);
}

async function show(editor: Editor, target: Open, info: Info) {
  const { size, stamp } = info;
  const location = { ticket: target.root.ticket, path: target.path };
  const fetch = (start: number, seek: number | null = null, hex = info.kind === "binary") =>
    request("slice", { location, stamp, start, seek, hex }, part);
  const gate = editor.gate.begin(editor.active.id);
  const first = await fetch(0);
  if (
    !editor.gate.isCurrent(gate) ||
    !editor.project.rootFor(location.ticket) ||
    first.kind !== "page"
  )
    return;
  editor.overlay?.();
  const region = node("section", "large-reader");
  region.setAttribute("aria-label", target.path);
  const title = node("div", "hstack large-title");
  const label = node("strong", "truncate", target.path);
  label.title = target.path;
  title.append(label, node("span", "secondary", `只读 · ${size.toLocaleString()} B`));
  const bar = node("div", "hstack large-controls");
  const text = node("pre", "large-body");
  text.tabIndex = 0;
  text.setAttribute("aria-label", "分块内容");
  const progress = node("div", "large-progress");
  progress.setAttribute("role", "status");
  const previous = control("上一块", () => move(Math.max(0, current.start - width())));
  const next = control("下一块", () => move(current.end));
  let current = first;
  let seq = 0;
  const width = () => (current.hex ? 4096 : 65536);
  const valid = (n: number) =>
    seq === n && region.isConnected && !!editor.project.rootFor(location.ticket);
  const draw = (result: Part) => {
    if (result.kind !== "page") throw "command.invalid";
    current = result;
    text.textContent = result.text;
    text.scrollTo(0, 0);
    previous.disabled = result.start === 0;
    next.disabled = result.end >= size;
    progress.textContent = `${result.hex ? "二进制或无法解码 · 十六进制" : "UTF-8"} · 字节 ${result.start.toLocaleString()} – ${result.end.toLocaleString()} / ${size.toLocaleString()}`;
  };
  async function move(at: number, last = false) {
    const n = ++seq;
    const result = await fetch(at);
    if (!valid(n)) return;
    draw(result);
    if (last) {
      text.scrollTop = text.scrollHeight;
      text.scrollLeft = text.scrollWidth;
    }
  }
  async function jump() {
    const raw = await query(
      "定位到行号或字节",
      "1",
      "输入行号，或用 @ 加从零开始的字节位置，如 @4096。按 Esc 停止。",
    );
    if (!/^@?[0-9]{1,16}$/.test(raw)) throw "command.invalid";
    if (raw.startsWith("@")) {
      const at = Number(raw.slice(1));
      if (at >= size) throw "command.invalid";
      return move(at);
    }
    let remaining = Number(raw) - 1;
    if (current.hex || remaining < 0 || remaining > size) throw "command.invalid";
    const n = ++seq;
    let offset = 0;
    while (remaining) {
      const r = await fetch(offset, remaining);
      if (!valid(n)) return;
      if (r.kind !== "cursor" || r.start <= offset || r.start > size) throw "command.invalid";
      offset = r.start;
      remaining = r.remaining;
      progress.textContent = `定位中 · ${Math.round((offset * 100) / size)}% · Esc 停止`;
      if (offset === size && remaining) {
        progress.textContent = "没有这一行";
        return;
      }
    }
    await move(offset);
  }
  const finish = () => {
    ++seq;
    editor.gate.begin(editor.active.id);
    region.remove();
    editor.overlay = undefined;
    editor.views.inert = false;
    editor.render();
  };
  const leave = () => {
    finish();
    editor.view?.focus();
  };
  bar.append(
    control("开头", () => move(0)),
    previous,
    next,
    control("末尾", () => move(Math.max(0, size - width()), true)),
    control("定位…", jump),
    control("停止", () => {
      ++seq;
      editor.gate.begin(editor.active.id);
      progress.textContent = "已停止，保留上一块";
    }),
  );
  if (info.kind === "large" && size <= 64 * 1024 * 1024 && !first.hex) {
    bar.append(
      control("完整打开…", async () => {
        if (
          (await ask(
            "切换为完整编辑？",
            `${(size / 1048576).toFixed(2)} MiB。读取、生成撤销记录和保存都可能占用较多内存，长行可能影响交互。只对可信项目开放写入。`,
            ["完整打开"],
          )) !== 0
        )
          return;
        if (!region.isConnected) return;
        ++seq;
        progress.textContent = "完整载入中，按停止可以取消切换";
        await editor.open({ ...target, pin: true, focus: true }, false, { mode: "full" });
      }),
    );
  }
  title.append(control("关闭分块视图", leave, "close", true, "push"));
  region.append(title, bar, text, progress);
  region.onkeydown = (e) => {
    if (e.isComposing) return;
    if (e.key === "Escape") {
      e.preventDefault();
      ++seq;
      editor.gate.begin(editor.active.id);
      progress.textContent = "已停止，⌘W 关闭分块视图";
    }
    if (
      e.key === "PageDown" &&
      text.scrollTop + text.clientHeight >= text.scrollHeight - 2 &&
      !next.disabled
    ) {
      e.preventDefault();
      act(() => move(current.end));
    }
    if (e.key === "PageUp" && text.scrollTop === 0 && !previous.disabled) {
      e.preventDefault();
      act(() => move(Math.max(0, current.start - width()), true));
    }
  };
  editor.overlay = finish;
  editor.views.inert = true;
  editor.render();
  element("pages").append(region);
  draw(first);
  status("分块阅读 · 关闭后返回原编辑位置");
  if (target.focus) text.focus();
}
