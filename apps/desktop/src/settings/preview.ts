import { ask, status } from "../shell/controls.js";

type Position = "right" | "bottom";
export class LayoutPreview {
  private value: Position | undefined;
  private reverse: (() => void) | undefined;
  private revision = 0;
  constructor(private changed: () => void) {}
  position(fallback: unknown): Position {
    return this.value ?? (fallback === "right" ? "right" : "bottom");
  }
  reset() {
    this.revision++;
    this.value = undefined;
    this.reverse = undefined;
  }
  async preview(next: Position, fallback: unknown) {
    const before = this.position(fallback);
    if (before === next) {
      status("终端已在指定位置");
      return;
    }
    const label = (p: Position) => (p === "right" ? "右侧" : "底部");
    const version = ++this.revision;
    const previous = this.value;
    const expires = performance.now() + 120000;
    if (
      (await ask(
        "移动终端",
        `仅当前窗口 · ${label(before)} → ${label(next)}\n保留终端会话，无需重启。120 秒内可确认。`,
        ["移动"],
      )) !== 0
    )
      return;
    if (version !== this.revision || performance.now() >= expires) throw "command.stale";
    this.value = next;
    const until = performance.now() + 1800000;
    this.reverse = () => {
      if (performance.now() >= until || this.value !== next) throw "command.stale";
      this.reset();
      this.value = previous;
      this.changed();
      status("已撤销终端位置");
    };
    this.changed();
    status(`终端已移到${label(next)} · 可在设置中撤销`);
  }
  get available() {
    return !!this.reverse;
  }
  undo() {
    this.reverse?.();
  }
}
