import { invoke } from "@tauri-apps/api/core";
import { explain, type Provider, type Target, TerminalPanel } from "./terminal.js";

function required<T extends HTMLElement = HTMLElement>(selector: string) {
  const el = document.querySelector<T>(selector);
  if (!el) throw new Error(`Missing ${selector}`);
  return el;
}
function button(id: string) {
  return required<HTMLButtonElement>(`#${id}`);
}
const notice = (message: string) => {
  required("#notice").textContent = message;
};
const dialog = required<HTMLDialogElement>("dialog");
function confirmAction(message: string, action: () => void) {
  if (dialog.open) return;
  required("dialog p").textContent = message;
  button("accept").onclick = () => {
    dialog.close();
    action();
  };
  button("cancel").onclick = () => dialog.close();
  dialog.showModal();
}

let started = false;
function change(target: Target | undefined) {
  if (target) started = true;
  button("start").disabled = !!target;
  button("resume").disabled = !!target || !started;
  for (const name of ["stop", "path", "text", "unicode"]) button(name).disabled = !target;
}

const panel = new TerminalPanel(required("#term"), notice, change, (text, target) =>
  confirmAction(`插入以下文本？\n${text.slice(0, 1000)}`, () => insert(text, target)),
);

function insert(text: string, target = panel.target) {
  if (!target) return;
  void panel.insert(text, target).then(
    () => notice("已写入终端，请核对输入框。未附加回车。"),
    (error) => notice(explain(error)),
  );
}
const askStop = () =>
  confirmAction("结束本次终端进程？未提交的草稿将丢失。", () => void panel.stop());
void invoke<Provider>("requested")
  .then((provider) => {
    if (provider !== "claude" && provider !== "codex") throw new Error("cli.unknown");
    button("start").textContent = provider === "claude" ? "启动 Claude Code" : "启动 Codex";
    required("code").textContent =
      provider === "claude"
        ? "claude --permission-mode manual"
        : "codex --sandbox read-only --ask-for-approval on-request";
    button("start").onclick = () => void panel.start(provider);
    button("resume").onclick = () => void panel.start(provider, true);
    button("start").disabled = false;
  })
  .catch((error) => notice(explain(error)));
button("stop").onclick = askStop;
button("path").onclick = () => insert("api/orders/handler.go:42-61");
button("text").onclick = () =>
  insert("// shop — order line 51\n本地订单🍎\n// shop — order line 53");
button("unicode").onclick = () => insert("资料/带 空格.ts");
button("minus").onclick = () => panel.zoom(-1);
button("plus").onclick = () => panel.zoom(1);
window.addEventListener("confirm-stop", askStop);
window.addEventListener("pagehide", () => panel.dispose(), { once: true });
