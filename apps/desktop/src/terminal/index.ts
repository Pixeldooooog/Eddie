import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { type Keyboard, output, type Panel } from "../../../../contracts/panels/index.js";
import { node } from "../dom.js";
import { request } from "../ipc.js";
import { act, report, status } from "../shell/controls.js";

interface Callbacks {
  paste: (panel: Panel, text: string) => unknown;
  end: (panel: Panel, code: number | null) => void;
  decorate?: (term: Terminal) => void;
}
const okay = (v: unknown): v is true => v === true;
export function keyboard(data: string, enter: boolean): Keyboard {
  if (data === "\r" && enter) return { type: "return" };
  if (!data || /[\r\n]/.test(data) || new TextEncoder().encode(data).length > 4096)
    throw "terminal.key";
  return { type: "key", data };
}
export class ConsoleView {
  readonly node = node("div", "terminal-view");
  readonly term: Terminal;
  readonly addon = new FitAddon();
  private observer: ResizeObserver;
  private enter = false;
  private tail = Promise.resolve();
  private count = 0;
  private closed = false;
  private attached: Panel | undefined;
  private lifetime = new AbortController();
  constructor(
    mount: HTMLElement,
    private hooks: Callbacks,
    size = 13,
  ) {
    this.node.dataset.focus = "";
    this.node.tabIndex = -1;
    mount.append(this.node);
    const term = new Terminal({
      fontSize: size,
      fontFamily: '"SF Mono", Menlo, monospace',
      lineHeight: 1.23,
      scrollback: 3000,
      cursorBlink: true,
      logLevel: "off",
      allowProposedApi: false,
      allowTransparency: false,
      theme: {
        background: "#171b20",
        foreground: "#e0e7ed",
        cursor: "#99e7bb",
        selectionBackground: "#395268",
      },
      linkHandler: { activate: () => status("终端链接仅能用于打开经检查的文件位置。") },
    });
    this.term = term;
    this.node.addEventListener(
      "paste",
      (e) => {
        e.preventDefault();
        e.stopImmediatePropagation();
        const panel = this.attached;
        if (!e.isTrusted || !panel) return;
        const text = e.clipboardData?.getData("text/plain");
        if (text) act(() => this.hooks.paste(panel, text));
      },
      { capture: true, signal: this.lifetime.signal },
    );
    term.loadAddon(this.addon);
    term.open(this.node);
    term.parser.registerOscHandler(52, () => true);
    term.parser.registerOscHandler(8, () => true);
    this.hooks.decorate?.(term);
    term.onKey(({ domEvent: e }) => {
      this.enter = e.key === "Enter" && e.isTrusted && !e.isComposing && e.keyCode !== 229;
      if (this.enter)
        queueMicrotask(() => {
          this.enter = false;
        });
    });
    term.onData((data) => {
      const panel = this.attached;
      if (!panel) return;
      const enter = this.enter;
      this.enter = false;
      act(() => {
        const key = keyboard(data, enter);
        return this.enqueue(panel, () => request("panel", { action: "input", panel, key }, okay));
      });
    });
    term.onResize(({ cols, rows }) => {
      const panel = this.attached;
      if (panel)
        act(() =>
          this.enqueue(panel, () =>
            request("panel", { action: "resize", panel, cols, rows }, okay),
          ),
        );
    });
    this.observer = new ResizeObserver(() => this.fit());
    this.observer.observe(this.node);
    this.fit();
  }
  fit() {
    if (!this.closed && this.node.clientHeight > 30 && this.node.clientWidth > 40) {
      const d = this.addon.proposeDimensions();
      if (d)
        this.term.resize(Math.min(800, Math.max(2, d.cols)), Math.min(300, Math.max(1, d.rows)));
    }
  }
  size(value: number) {
    this.term.options.fontSize = Math.min(36, Math.max(9, value));
    this.fit();
  }
  toggleReader() {
    if (this.closed) throw "command.stale";
    const enabled = !this.term.options.screenReaderMode;
    this.term.options.screenReaderMode = enabled;
    status(enabled ? "当前面板已开启读屏支持" : "当前面板已关闭读屏支持");
  }
  focus() {
    this.fit();
    this.term.focus();
  }
  get running() {
    return this.attached;
  }
  attach(panel: Panel) {
    if (this.closed || this.attached) throw "command.stale";
    this.attached = panel;
    this.fit();
    this.read(panel).catch(report);
  }
  enqueue(panel: Panel, send: () => Promise<unknown>) {
    if (this.count >= 64) throw "service.busy";
    this.count++;
    const next = this.tail
      .then(async () => {
        if (this.attached !== panel || this.closed) throw "command.stale";
        await send();
      })
      .finally(() => {
        this.count--;
      });
    this.tail = next.catch(() => {});
    return next;
  }
  private async read(panel: Panel) {
    let idle = 0;
    while (this.attached === panel && !this.closed) {
      try {
        const chunk = await request("panel", { action: "pull", panel }, output);
        if (this.attached !== panel || this.closed) return;
        if (chunk.exited) {
          this.attached = undefined;
          this.hooks.end(panel, chunk.code);
          return;
        }
        if (!chunk.data.length) {
          idle = Math.min(120, idle + 8);
          await new Promise((r) =>
            setTimeout(r, this.node.clientHeight ? idle : Math.max(90, idle)),
          );
        } else {
          idle = 0;
          await new Promise<void>((done) => this.term.write(new Uint8Array(chunk.data), done));
        }
      } catch (e) {
        if (this.closed || this.attached !== panel) return;
        if (e === "service.busy") {
          await new Promise((r) => setTimeout(r, 100));
          continue;
        }
        this.attached = undefined;
        this.hooks.end(panel, null);
        void request("panel", { action: "stop", panel }, okay).catch(() => {});
        throw e;
      }
    }
  }
  async stop() {
    const panel = this.attached;
    if (!panel) return;
    try {
      await request("panel", { action: "stop", panel }, okay);
    } catch (e) {
      if (e !== "command.stale") throw e;
    }
    if (this.attached === panel) {
      this.attached = undefined;
      this.hooks.end(panel, null);
    }
  }
  dispose() {
    this.closed = true;
    this.lifetime.abort();
    this.observer.disconnect();
    this.attached = undefined;
    this.term.dispose();
    this.node.remove();
  }
}
