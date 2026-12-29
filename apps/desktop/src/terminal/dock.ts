import { element, node } from "../dom.js";
import type { Editor } from "../editor/index.js";
import { control } from "../shell/controls.js";
import type { Sections } from "../shell/sections.js";

export class TerminalDock {
  private right = false;
  private panels = element("panels");
  private button = control("终端", () => this.show());
  private agents = control("返回助手", () => this.hide());
  readonly page = node("div", "section-page vstack fill");
  private placeholder: HTMLElement;
  constructor(
    private editor: Editor,
    private bottom: Sections,
    private focus: () => void,
  ) {
    this.placeholder = bottom.add("terminal", "终端", () => (this.right ? this.show() : focus()));
    element("assistant-tabs").append(this.button, this.agents);
    this.placeholder.append(this.page);
    this.button.hidden = this.agents.hidden = true;
    const update = () => {
      const right = editor.prefs.position === "right";
      if (this.right === right) return;
      const active = document.activeElement;
      const restore = active instanceof HTMLElement && this.page.contains(active);
      this.hide();
      this.right = right;
      this.button.hidden = !right;
      if (right) {
        this.placeholder.replaceChildren(control("打开右侧终端", () => this.show()));
        element("assistant").append(this.page);
        this.page.hidden = true;
        if (
          restore ||
          (this.bottom.active === "terminal" && this.editor.explorer.shell.visible("bottom"))
        )
          this.show();
      } else {
        this.placeholder.replaceChildren(this.page);
        this.page.hidden = false;
        if (restore) this.show();
      }
      if (restore) active.focus();
    };
    editor.prefs.watch(update);
    element("assistant-tabs").addEventListener(
      "click",
      (e) => {
        if (e.target instanceof Node && !this.button.contains(e.target)) this.hide();
      },
      true,
    );
    this.panels.addEventListener("show-agents", () => this.hide());
    update();
  }
  private hide() {
    this.panels.hidden = false;
    this.agents.hidden = true;
    this.button.hidden = !this.right;
    if (this.right) this.page.hidden = true;
  }
  show() {
    if (!this.right) {
      this.bottom.select("terminal");
      return;
    }
    this.panels.hidden = true;
    this.page.hidden = false;
    this.button.hidden = true;
    this.agents.hidden = false;
    this.editor.explorer.shell.focus("assistant");
    this.focus();
  }
  get visible() {
    return this.page.getClientRects().length > 0;
  }
}
