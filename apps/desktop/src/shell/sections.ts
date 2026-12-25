import { element, node } from "../dom.js";
import { control } from "./controls.js";
import type { Shell } from "./index.js";

export class Sections {
  private items = new Map<
    string,
    { button: HTMLButtonElement; page: HTMLElement; show?: () => void }
  >();
  active = "";
  private tabs: HTMLElement;
  readonly parent: HTMLElement;
  constructor(
    private shell: Shell,
    private area: "left" | "bottom",
  ) {
    this.tabs = element(area === "left" ? "sidebar-tabs" : "tool-tabs");
    this.parent = element(area === "left" ? "sidebar-content" : "tool-content");
  }
  add(id: string, title: string, show?: () => void) {
    const page = node("div", "section-page vstack");
    page.id = `section-${id}`;
    const button = control(title, () => this.select(id));
    button.setAttribute("aria-controls", page.id);
    this.items.set(id, { button, page, ...(show ? { show } : {}) });
    this.tabs.append(button);
    this.parent.append(page);
    page.hidden = !!this.active;
    if (!this.active) this.select(id, false);
    return page;
  }
  select(id: string, focus = true) {
    const item = this.items.get(id);
    if (!item) return;
    this.active = id;
    for (const [other, view] of this.items) {
      view.button.setAttribute("aria-pressed", String(other === id));
      view.page.hidden = other !== id;
    }
    if (focus) {
      this.shell.focus(this.area);
      (item.page.querySelector<HTMLElement>("[data-focus]") ?? item.button).focus();
    }
    item.show?.();
  }
}
