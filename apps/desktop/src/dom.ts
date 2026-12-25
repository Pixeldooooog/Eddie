export function element(id: string) {
  const result = document.getElementById(id);
  if (!result) throw new Error(`Missing element #${id}`);
  return result;
}
export function button(id: string) {
  const node = element(id);
  if (!(node instanceof HTMLButtonElement)) throw new Error("Expected button");
  return node;
}
export function node<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
) {
  const child = document.createElement(tag);
  child.className = className;
  if (text !== undefined) child.textContent = text;
  return child;
}

export function notice(message: string) {
  element("notice").textContent = message;
}

export function choose(
  title: string,
  preview: string,
  options: string[],
  accept: (index: number) => void,
) {
  const dialog = element("choice");
  if (!(dialog instanceof HTMLDialogElement) || dialog.open) return;
  element("question").textContent = title;
  element("preview").textContent = preview;
  element("options").replaceChildren(
    ...options.map((text, index) => {
      const option = node("button", "choice", text);
      option.type = "button";
      option.onclick = () => {
        dialog.close();
        accept(index);
      };
      return option;
    }),
  );
  dialog.onclose = () => {
    element("preview").textContent = "";
    element("options").replaceChildren();
  };
  button("cancel").onclick = () => dialog.close();
  dialog.showModal();
}

export function fileIcon(path: string) {
  const extension = path.split(".").at(-1) ?? "";
  const codes: Record<string, string> = { go: "Go", ts: "TS", json: "{}", md: "M↓" };
  return node("span", `fileIcon ${extension}`, codes[extension] ?? "·");
}
