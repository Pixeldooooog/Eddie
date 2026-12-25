import { invoke } from "@tauri-apps/api/core";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { type Input, keyboard, paste } from "./input.js";

export type Provider = "claude" | "codex";
export type Target = { id: number; provider: Provider };
const messages = new Map([
  ["cli.missing", "未找到本机 CLI，请安装后从终端重开。"],
  ["cli.path", "不允许从合成项目启动程序。"],
  ["cli.launch", "未能创建终端，请检查本机 CLI 和终端权限。"],
  ["panel.stale", "原面板已关闭，本次没有转投其他面板。"],
  ["panel.busy", "已有终端在运行，请先停止。"],
  ["terminal.exited", "CLI 已退出。可在同一合成项目继续。"],
  ["terminal.write", "写入失败，可能只写入了一部分，请先检查输入框。"],
  ["terminal.size", "尺寸同步失败，请重新调整窗口。"],
  ["paste.size", "需选择 1 至 16,384 字节的文本。"],
  ["paste.mode", "终端尚未就绪或未开启安全粘贴，本次没有插入。"],
  ["paste.control", "包含不安全的控制字符，本次没有插入。"],
  ["keyboard.invalid", "请手动按回车提交，多行内容请用粘贴。"],
  ["input.busy", "输入队列已满，请核对终端。"],
]);
export function explain(error: unknown) {
  return (
    messages.get(error instanceof Error ? error.message : String(error)) ??
    "终端操作失败，请检查窗口后重试。"
  );
}

type Session = Target & { term: Terminal; fit: FitAddon };

export class TerminalPanel {
  private current: Session | undefined;
  private visible: Terminal | undefined;
  private observer: ResizeObserver;
  private busy = false;
  private enter = false;
  private size = 13;
  private sends = Promise.resolve();
  private queued = 0;
  private readonly lifetime = new AbortController();
  constructor(
    private readonly mount: HTMLElement,
    private readonly notice: (message: string) => void,
    private readonly change: (session: Target | undefined) => void,
    private readonly askPaste: (body: string, target: Target) => void,
    private readonly decorate?: (term: Terminal) => void,
  ) {
    const options = { capture: true, signal: this.lifetime.signal };

    mount.addEventListener(
      "paste",
      (e) => {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.isTrusted || !this.current) return;
        const text = e.clipboardData?.getData("text/plain");
        if (text) this.askPaste(text, this.current);
      },
      options,
    );
    this.observer = new ResizeObserver(() => this.fit());
    this.observer.observe(mount);
  }

  get target(): Target | undefined {
    const s = this.current;
    return s && { id: s.id, provider: s.provider };
  }
  focus() {
    this.current?.term.focus();
  }
  fit() {
    const s = this.current;
    if (!s || this.mount.clientWidth < 40 || this.mount.clientHeight < 30) return;
    s.fit.fit();
  }
  zoom(delta: number) {
    this.size = Math.min(22, Math.max(10, this.size + delta));
    if (this.current) {
      this.current.term.options.fontSize = this.size;
      this.fit();
    }
  }

  private create() {
    this.visible?.dispose();
    this.mount.replaceChildren();
    const term = new Terminal({
      fontFamily: '"SF Mono", Menlo, monospace',
      fontSize: this.size,
      lineHeight: 1.23,
      cursorBlink: true,
      scrollback: 3000,
      logLevel: "off",
      theme: {
        background: "#171b20",
        foreground: "#e0e7ed",
        cursor: "#99e7bb",
        selectionBackground: "#395268",
      },
      linkHandler: { activate: () => this.notice("链接仅支持本项目内的源码位置。") },
    });
    this.visible = term;
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(this.mount);
    term.parser.registerOscHandler(52, () => true);
    this.decorate?.(term);
    fit.fit();
    return { term, fit };
  }

  async start(provider: Provider, resume = false) {
    if (this.current || this.busy) return;
    this.busy = true;
    try {
      const { term, fit } = this.create();
      const id = await invoke<number>("start", {
        provider,
        resume,
        cols: term.cols,
        rows: term.rows,
      });
      const session = { term, fit, provider, id };
      this.current = session;
      term.onKey(({ domEvent: e }) => {
        this.enter = e.isTrusted && e.key === "Enter" && !e.isComposing && e.keyCode !== 229;
        if (this.enter)
          queueMicrotask(() => {
            this.enter = false;
          });
      });
      term.onData((data) => {
        if (session !== this.current) return;
        try {
          const input = keyboard(data, this.enter);
          this.enter = false;
          void this.enqueue(session, input).catch((error) => this.notice(explain(error)));
        } catch (error) {
          this.notice(explain(error));
        }
      });
      term.onResize(({ cols, rows }) => {
        if (session !== this.current) return;
        void invoke("resize", { id, cols, rows }).catch((error) => this.notice(explain(error)));
      });
      this.change(session);
      this.notice("请在原版 CLI 内操作。插入后由你按回车。");
      this.fit();
      term.focus();
      void this.pull(session);
    } catch (error) {
      this.notice(explain(error));
      this.change(undefined);
    } finally {
      this.busy = false;
    }
  }

  private async pull(s: Session) {
    while (this.current === s) {
      try {
        const data = await invoke<ArrayBuffer>("pull", { id: s.id });
        if (this.current !== s) return;
        if (!(data instanceof ArrayBuffer) || data.byteLength > 16384)
          throw new Error("terminal.data");
        if (!data.byteLength) {
          await new Promise((resolve) => setTimeout(resolve, 25));
          continue;
        }
        await new Promise<void>((done) => s.term.write(new Uint8Array(data), done));
      } catch (error) {
        if (this.current === s) {
          this.notice(explain(error));
          this.current = undefined;
          this.change(undefined);
          if (error !== "terminal.exited")
            void invoke("stop", { id: s.id }).catch(() => this.notice("无法确认进程已退出。"));
        }
        return;
      }
    }
  }

  private enqueue(s: Session, input: Input) {
    if (this.queued >= 64) throw new Error("input.busy");
    this.queued++;
    const next = this.sends
      .then(async () => {
        if (this.current !== s) throw new Error("panel.stale");
        await invoke<void>("input", { id: s.id, input });
      })
      .finally(() => {
        this.queued--;
      });
    this.sends = next.catch(() => {
      /* Returned promise reports the error to the caller. */
    });
    return next;
  }

  async insert(text: string, target: Target) {
    const s = this.current;
    if (!s || s.id !== target.id || s.provider !== target.provider) throw new Error("panel.stale");
    await this.enqueue(s, paste(text, s.term.modes.bracketedPasteMode));
    if (this.current === s) s.term.focus();
  }

  async stop() {
    const s = this.current;
    if (!s || this.busy) return;
    this.busy = true;
    try {
      await invoke("stop", { id: s.id });
      this.current = undefined;
      this.change(undefined);
      this.notice("终端已停止。");
    } catch (error) {
      this.notice(explain(error));
    } finally {
      this.busy = false;
    }
  }

  dispose() {
    this.lifetime.abort();
    this.observer.disconnect();
    this.current = undefined;
    this.visible?.dispose();
  }
}
