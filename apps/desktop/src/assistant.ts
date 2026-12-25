import {
  explain,
  type Provider,
  type Target,
  TerminalPanel,
} from "../../../tests/live/ui/terminal.js";
import { button, choose, element, notice } from "./dom.js";
import { type Location, linkSource } from "./links.js";
import { type Files, sensitive } from "./sample.js";

export function attachAssistant(
  provider: Provider,
  root: string,
  files: () => Files,
  jump: (location: Location) => void,
  changed: () => void,
) {
  const name = provider === "claude" ? "Claude Code" : "Codex";
  const intro = element("intro"),
    term = element("term");
  let started = false;
  const panel = new TerminalPanel(term, notice, session, confirmClipboard, (terminal) =>
    linkSource(terminal, files, root, jump, () => notice("按住 ⌘ 点击项目路径，回到源行。")),
  );
  function session(target: Target | undefined) {
    if (target) started = true;
    element("lamp").classList.toggle("running", !!target);
    element("state").textContent = target ? "运行中 · 手动提交" : started ? "已退出" : "未启动";
    intro.hidden = started;
    term.hidden = !started;
    button("restart").hidden = !!target || !started;
    button("resume").hidden = !!target || !started;
    button("stop").hidden = !target;
    button("focus").hidden = started && !target;
    for (const key of ["focus", "plus", "minus"]) button(key).disabled = !target;
    for (const key of ["start", "resume", "restart"]) button(key).disabled = !!target;
    changed();
  }
  function launch(resume: boolean) {
    for (const key of ["start", "resume", "restart"]) button(key).disabled = true;
    intro.hidden = true;
    term.hidden = false;
    element("state").textContent = "正在启动…";
    void panel.start(provider, resume);
  }
  function confirmClipboard(text: string, target: Target) {
    if (new TextEncoder().encode(text).length > 16384) {
      notice(explain("paste.size"));
      return;
    }
    const warning = sensitive(text) ? "可能含敏感内容，仍要粘贴？" : `粘贴到 ${name}？`;
    choose(warning, text, ["仅粘贴，不提交"], () => void send(panel, text, target));
  }
  const askStop = () =>
    choose(`停止 ${name}？`, "未提交的终端草稿将丢失。", ["停止进程"], () => void panel.stop());
  element("provider").textContent = name;
  element("command").textContent =
    provider === "claude"
      ? "claude --permission-mode manual"
      : "codex --sandbox read-only --ask-for-approval on-request";
  button("start").textContent = `启动 ${name}`;
  button("start").disabled = false;
  button("start").onclick = button("restart").onclick = () => launch(false);
  button("resume").onclick = () => launch(true);
  button("stop").onclick = askStop;
  button("focus").onclick = () => panel.focus();
  button("minus").onclick = () => panel.zoom(-1);
  button("plus").onclick = () => panel.zoom(1);
  window.addEventListener("confirm-stop", askStop);
  window.addEventListener(
    "pagehide",
    () => {
      window.removeEventListener("confirm-stop", askStop);
      panel.dispose();
    },
    { once: true },
  );
  return panel;
}

export async function send(panel: TerminalPanel, text: string, target: Target) {
  try {
    await panel.insert(text, target);
    notice("已写入终端，未附加回车。请核对 CLI 输入框。");
  } catch (error) {
    notice(explain(error));
  }
}
