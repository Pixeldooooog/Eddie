import { describe } from "../../../../contracts/commands/index.js";
import { element, node, notice } from "../dom.js";
import { type Icon, icon } from "./icons.js";

export function report(err: unknown) {
  if (err !== "command.cancelled" && err !== "workspace.expired") notice(describe(err));
}
export function act(handler: () => unknown) {
  try {
    Promise.resolve(handler()).catch(report);
  } catch (e) {
    report(e);
  }
}
export function control(
  label: string,
  run: () => unknown,
  symbol?: Icon,
  compact = false,
  klass = "",
) {
  const b = node("button", klass);
  b.type = "button";
  b.title = label;
  if (symbol) b.append(icon(symbol));
  if (!compact) b.append(node("span", "truncate", label));
  else b.setAttribute("aria-label", label);
  b.onclick = () => act(run);
  return b;
}
export function field(title: string, placeholder = "", value = "") {
  const input = node("input", "");
  input.autocomplete = "off";
  input.placeholder = placeholder;
  input.value = value;
  input.spellcheck = false;
  input.setAttribute("aria-label", title);
  return input;
}
export function status(message: string) {
  const out = element("notice");
  out.title = message;
  out.textContent = message;
}
export function dialog(title: string, css = "") {
  const box = node("dialog", css);
  const head = node("div", "dialog-heading");
  const h = node("h2", "", title);
  box.setAttribute("aria-label", title);
  head.append(
    h,
    control("关闭", () => box.close(), "close", true),
  );
  const content = node("div", "dialog-body");
  box.append(head, content);
  box.addEventListener("close", () => box.remove(), { once: true });
  document.body.append(box);
  return { box, content };
}
export function ask(
  title: string,
  message: string,
  choices: readonly string[],
  input?: HTMLInputElement,
): Promise<number> {
  const { box, content } = dialog(title);
  const footer = node("div", "choices");
  const text = node("pre", "description", message);
  if (message) content.append(text);
  if (input) content.append(input);
  const cancel = control("取消", () => box.close());
  footer.append(cancel);
  for (const [i, item] of choices.entries())
    footer.append(
      control(
        item,
        () => box.close(String(i)),
        undefined,
        false,
        i === choices.length - 1 ? "primary" : "",
      ),
    );
  content.append(footer);
  return new Promise((resolve) => {
    box.addEventListener(
      "close",
      () => resolve(box.returnValue === "" ? -1 : Number(box.returnValue)),
      { once: true },
    );
    box.showModal();
    (input ?? cancel).focus();
    if (input) {
      input.select();
      input.onkeydown = (e) => {
        if (!e.isComposing && e.key === "Enter") {
          e.preventDefault();
          box.close("0");
        }
      };
    }
  });
}
export async function query(title: string, initial = "", hint = "", accept = "确定") {
  const input = field(title, "", initial);
  const result = await ask(title, hint, [accept], input);
  if (result !== 0) throw "command.cancelled";
  return input.value;
}
