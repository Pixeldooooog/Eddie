import { reactTree } from "./reactTree.js";
import { type Frame, frames, type Mount } from "./scene.js";
import { solidTree } from "./solidTree.js";

function verify(root: HTMLElement, state: Frame) {
  const leaves = root.querySelectorAll('[aria-level="2"]');
  if (
    leaves.length !== state.rows.length ||
    root.querySelector('[aria-level="1"]')?.getAttribute("aria-expanded") !== String(state.expanded)
  )
    throw new Error("Wrong row count or open state");
  for (const [i, row] of state.rows.entries()) {
    const el = leaves[i];
    if (
      !el ||
      el.textContent !== row.name ||
      el.getAttribute("aria-selected") !== String(row.id === state.selected)
    )
      throw new Error(`Wrong name or selection at ${row.id}`);
  }
}

function trial(mount: Mount, host: HTMLElement) {
  const view = mount(host);
  let total = 0;
  try {
    const viewport = host.querySelector<HTMLElement>(".window");
    if (!viewport) throw new Error("No viewport");
    for (const frame of frames) {
      const begin = performance.now();
      view.commit(frame);
      viewport.scrollTop = frame.first * 20;
      const last = viewport.querySelector(".content")?.lastElementChild?.getBoundingClientRect();
      const edge = viewport.getBoundingClientRect().bottom;
      total += performance.now() - begin;
      if (frame.expanded && (!last || Math.abs(last.bottom - edge) > 1))
        throw new Error("Wrong scroll boundary");
      verify(host, frame);
    }
  } finally {
    view.dispose();
  }
  if (host.childElementCount) throw new Error("Leaked tree");
  return total;
}
function summary(numbers: number[]) {
  const sorted = [...numbers].sort((a, b) => a - b);
  const point = (q: number) => sorted[Math.ceil(q * numbers.length) - 1]?.toFixed(2);
  return [numbers.length, point(0.5), point(0.95), point(1)].join(" / ");
}

async function run(host: HTMLElement, out: HTMLElement) {
  const results = { React: [] as number[], Solid: [] as number[] };
  const names = ["React", "Solid"] as const;
  for (let i = 0; i < 35; i++) {
    out.textContent = `运行 ${i + 1} / 35`;
    await new Promise(requestAnimationFrame);
    if (document.visibilityState !== "visible") throw new Error("Window hidden");
    for (const name of i % 2 ? [...names].reverse() : names) {
      const time = trial(name === "React" ? reactTree : solidTree, host);
      if (i >= 5) results[name].push(time);
    }
  }
  const lines = names.map((name) => `${name}  ${summary(results[name])}`);
  out.textContent =
    `完成 · 每轮 ${frames.length} 次更新 · 样本 / P50 / P95 / 峰值 (ms)\n${lines.join("\n")}\n` +
    JSON.stringify(results, (_k, v) => (typeof v === "number" ? Number(v.toFixed(3)) : v));
}
const host = document.getElementById("host");
const output = document.getElementById("result");
if (host && output)
  void run(host, output).catch((error) => {
    output.textContent = String(error);
  });
