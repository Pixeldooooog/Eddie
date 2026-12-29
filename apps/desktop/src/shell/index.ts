import { element, notice } from "../dom.js";
import { act, control } from "./controls.js";
import { arrange, cycle, type Region, resize, restore, type Side, toggle } from "./layout.js";
import { type Action, keyName, Shortcuts } from "./shortcuts.js";

const sides = ["left", "assistant", "bottom"] as const;
const names = { left: "项目", assistant: "编程助手", bottom: "底部工具", editor: "编辑器" };
const layoutKey = "eddie.layout.v1";
function readLayout() {
  try {
    return restore(localStorage.getItem(layoutKey));
  } catch {
    return restore(null);
  }
}
export class Shell {
  readonly shortcuts = new Shortcuts();
  readonly surface = element("surface");
  readonly regions = {
    left: element("explorer"),
    assistant: element("assistant"),
    editor: element("reader"),
    bottom: element("bottom"),
  };
  private last = new Map<Region, HTMLElement>();
  private toggles = new Map<Side, HTMLButtonElement>();
  private state = readLayout();
  private scope = new AbortController();
  constructor() {
    const signal = this.scope.signal;
    const group = "视图";
    const shortcuts = { left: "⌘B", assistant: "⌥⌘B", bottom: "⌘J" };
    for (const side of sides) {
      const key = shortcuts[side];
      const id = `layout.${side}`;
      this.add({ id, title: `切换${names[side]}`, key, group, run: () => this.toggle(side) });
      const button = control(`${names[side]} · ${key}`, () => this.run(id), side, true);
      this.toggles.set(side, button);
      element("layout-tools").append(button);
      const region = this.regions[side];
      region.append(this.handle(side));
    }
    for (const region of [...sides, "editor"] as const) {
      this.regions[region].addEventListener(
        "focusin",
        (e) => {
          if (e.target instanceof HTMLElement) this.last.set(region, e.target);
          if (this.state.focus !== region) {
            this.state = { ...this.state, focus: region, back: this.state.focus };
            if (innerWidth < 904) this.render();
          }
        },
        { signal },
      );
    }
    this.add({
      id: "layout.editor",
      title: "返回编辑器",
      key: "⌘1",
      group,
      run: () => this.focus("editor"),
    });
    for (const [title, key, step] of [
      ["下一个区域", "F6", 1],
      ["上一个区域", "⇧F6", -1],
    ] as const) {
      this.add({
        id: `layout.cycle${step}`,
        title,
        key,
        group,
        run: () => this.focus(cycle(this.state, innerWidth, step)),
      });
    }
    window.addEventListener("resize", () => this.render(), { signal });
    document.addEventListener(
      "keydown",
      (e) => {
        if (
          e.defaultPrevented ||
          e.isComposing ||
          e.keyCode === 229 ||
          document.querySelector("dialog[open]")
        )
          return;
        const key = keyName(e);
        // Preserve the CLI's own key bindings and terminal escape handling.
        if (
          e.target instanceof Element &&
          e.target.closest(".terminal-view") &&
          ![
            "F6",
            "⇧F6",
            "⇧⌘E",
            "⇧⌘L",
            "⌘L",
            "⌘1",
            "⌘P",
            "⇧⌘P",
            "⌘,",
            "⌘B",
            "⌥⌘B",
            "⌘J",
            "⌃`",
            "⌘O",
            "⇧⌘O",
            "⇧⌘N",
            "⌃⌘L",
            "⌥⌘O",
            "⌥⌘P",
            "⌘=",
            "⌘-",
            "⌘0",
          ].includes(key)
        )
          return;
        if (key === "Escape" && innerWidth < 904 && this.state.focus !== "editor") {
          e.preventDefault();
          this.focus("editor");
          return;
        }
        if (this.shortcuts.conflicts.has(key)) {
          e.preventDefault();
          notice(`快捷键冲突 · ${key}，请从命令面板执行`);
          return;
        }
        const action = this.shortcuts.resolve(key, this.focusRegion);
        if (!action) return;
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) this.run(action.id);
      },
      { capture: true, signal },
    );
    this.render();
  }
  add(action: Action) {
    if (!this.shortcuts.register(action)) notice(`快捷键冲突 · ${action.key}`);
  }
  run(id: string) {
    const action = this.shortcuts.all.get(id);
    if (!action || action.enabled?.() === false) {
      notice("当前操作不可用");
      return;
    }
    act(action.run);
  }
  get focusRegion() {
    return this.state.focus;
  }
  visible(side: Side) {
    return !this.regions[side].hidden;
  }
  toggle(side: Side) {
    this.state = toggle(this.state, side, !this.visible(side));
    this.apply();
  }
  focus(region: Region) {
    this.state = toggle(this.state, region, true);
    this.apply();
  }
  private apply() {
    this.render();
    this.persist();
    const region = this.state.focus;
    const item = this.last.get(region);
    if (item?.isConnected && item.getClientRects().length) item.focus({ preventScroll: true });
    else
      (
        this.regions[region].querySelector<HTMLElement>("[data-focus]") ?? this.regions[region]
      ).focus();
  }
  private render() {
    const shape = arrange(this.state, innerWidth);
    this.surface.classList.toggle("narrow", shape.narrow);
    for (const side of sides) {
      this.regions[side].hidden = !shape.visible.includes(side);
      this.toggles.get(side)?.setAttribute("aria-pressed", String(!this.regions[side].hidden));
      const value = side === "bottom" ? Math.min(innerHeight - 232, shape.bottom) : shape[side];
      this.surface.style.setProperty(`--${side}`, `${value}px`);
    }
  }
  private persist() {
    try {
      localStorage.setItem(layoutKey, JSON.stringify(this.state));
    } catch {
      notice("无法保存窗口布局");
    }
  }
  private handle(side: Side) {
    const bar = document.createElement("button");
    bar.type = "button";
    bar.className = `resize resize-${side}`;
    bar.setAttribute("aria-label", `调整${names[side]}尺寸，方向键移动，双击复位`);
    const update = (size: number) => {
      this.state = resize(this.state, side, size);
      this.render();
    };
    bar.onpointerdown = (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      bar.setPointerCapture(e.pointerId);
      const first = this.state[side];
      bar.onpointermove = (next) =>
        update(
          first +
            (side === "bottom"
              ? e.clientY - next.clientY
              : side === "left"
                ? next.clientX - e.clientX
                : e.clientX - next.clientX),
        );
      bar.onlostpointercapture = () => {
        bar.onpointermove = null;
        this.persist();
      };
    };
    bar.onkeydown = (e) => {
      if (!e.key.startsWith("Arrow")) return;
      e.preventDefault();
      update(
        this.state[side] +
          (["ArrowRight", "ArrowDown"].includes(e.key) ? 1 : -1) * (side === "left" ? 12 : -12),
      );
      this.persist();
    };
    bar.ondblclick = () => {
      update(restore(null)[side]);
      this.persist();
    };
    return bar;
  }
  dispose() {
    this.scope.abort();
  }
}
export function theme(value: "dark" | "light" | "system") {
  document.documentElement.dataset.theme = value;
}
