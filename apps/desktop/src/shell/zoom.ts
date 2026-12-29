import { request } from "../ipc.js";
import { status } from "./controls.js";
import type { Shell } from "./index.js";
export function zoom(shell: Shell) {
  let scale = 100;
  const apply = async (delta: number) => {
    const next = delta === 0 ? 100 : Math.min(200, Math.max(70, scale + delta));
    await request("zoom", { percent: next }, (v): v is true => v === true);
    scale = next;
    status(`窗口缩放 ${scale}%`);
  };
  for (const [id, title, key, delta] of [
    ["in", "放大窗口内容", "⌘=", 10],
    ["out", "缩小窗口内容", "⌘-", -10],
    ["reset", "恢复窗口原始比例", "⌘0", 0],
  ] as const) {
    shell.add({
      id: `zoom.${id}`,
      group: "视图",
      keywords: "缩放",
      title,
      key,
      run: () => apply(delta),
    });
  }
}
