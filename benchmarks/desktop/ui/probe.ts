import type { EditorState } from "@codemirror/state";
import { invoke } from "@tauri-apps/api/core";
import { loadText, partBytes } from "./chunks.js";
import { ready, report } from "./measure.js";
import { Views } from "./views.js";

const MiB = 2 ** 20;
const scenarios = {
  S0: [],
  S1: [["main.go", MiB]],
  S2: [
    ["item-00000.ts", 10486],
    ["item-00001.go", 10486],
    ["item-00002.py", 10486],
    ["item-00003.rs", 10486],
    ["item-00004.java", 10486],
  ],
  S4: [
    ["long.json", 20 * MiB],
    ["events.log", 100 * MiB],
    ["all-bytes.bin", 256],
    ["invalid.txt", 6],
    ["S1/main.go", MiB],
  ],
} as const;
type Scenario = keyof typeof scenarios;

function element(id: string) {
  const el = document.getElementById(id);
  if (!el) throw new Error("Missing element");
  return el;
}

const status = element("status");
const cancel = element("cancel");
const split = element("split");
const views = new Views(element("editors"), element("keys"));
const states = new Map<number, EditorState>();
let active = -1;
let sample: Scenario;
let pending: AbortController | undefined;
let didStart = false;

function stop() {
  if (!pending) return;
  pending.abort();
  pending = undefined;
  cancel.hidden = true;
  report("cancel", performance.now());
  status.textContent = "已取消 · 保留上个完整视图";
}
cancel.onclick = stop;

async function read(index: number, tail: boolean, signal: AbortSignal) {
  const item = scenarios[sample][index];
  if (!item) throw new RangeError("No such sample");
  const [name, size] = item;
  const chunk = (offset: number) => invoke<ArrayBuffer>("read_part", { index, offset });
  const isLog = name === "events.log";
  if (name === "all-bytes.bin" || name === "invalid.txt") {
    const bytes = new Uint8Array(await chunk(0));
    if (bytes.length !== size) throw new Error("Length mismatch");
    const label = size === 6 ? "无效 UTF-8" : "二进制";
    const rows: string[] = [];
    for (let i = 0; i < bytes.length; i += 16) {
      rows.push(
        Array.from(bytes.slice(i, i + 16), (byte) => byte.toString(16).padStart(2, "0")).join(" "),
      );
    }
    return `${label} · 只读 · ${size} B\n\n${rows.join("\n")}`;
  }
  return loadText(isLog ? partBytes : size, chunk, signal, tail && isLog ? size - partBytes : 0);
}

function show(index: number, content: string | EditorState, tail: boolean) {
  const name = scenarios[sample][index]?.[0] ?? "空工作区";
  const log = name === "events.log";
  const readOnly = sample === "S4" && index !== 4;
  if (sample === "S2" && views.current) states.set(active, views.current);
  views.show(content, readOnly, sample === "S1" || sample === "S2");
  active = index;
  split.setAttribute("aria-pressed", "false");
  for (const [i, button] of Array.from(element("tabs").children).entries()) {
    button.setAttribute("aria-pressed", String(i === index));
  }
  element("head").hidden = element("tail").hidden = !log && name !== "long.json";
  const range = log ? (tail ? "末尾 512 KiB" : "开头 512 KiB") : name;
  status.textContent = readOnly ? `只读 · ${range}` : `${name} · 纯文本`;
  if (tail) views.edge(true);
  if (!didStart) {
    didStart = true;
    ready();
  }
}

async function openFile(index: number, tail = false) {
  stop();
  const controller = new AbortController();
  pending = controller;
  cancel.hidden = false;
  status.textContent = "读取中…";
  try {
    const result = states.get(index) ?? (await read(index, tail, controller.signal));
    if (pending === controller) show(index, result, tail);
  } catch {
    if (pending === controller) {
      report("loadFailure", performance.now());
      status.textContent = "读取失败 · 请核对样本和清单";
    }
  } finally {
    if (controller === pending) {
      pending = undefined;
      cancel.hidden = true;
    }
  }
}

function configure() {
  split.onclick = () => split.setAttribute("aria-pressed", String(views.split()));
  let size = 100;
  for (const [id, delta] of [
    ["minus", -10],
    ["plus", 10],
  ] as const) {
    element(id).onclick = () => {
      size = Math.max(70, Math.min(200, size + delta));
      element("scale").textContent = `${size}%`;
      document.documentElement.style.setProperty("--font", `${size * 0.14}px`);
      views.resize();
      report("zoom", size);
    };
  }
  for (const tail of [true, false]) {
    element(tail ? "tail" : "head").onclick = () => {
      if (active === 1) void openFile(active, tail);
      else views.edge(tail);
    };
  }
}

async function start() {
  const id = await invoke<string>("scenario");
  if (!Object.hasOwn(scenarios, id)) throw new Error("Invalid scenario");
  sample = id as Scenario;
  element("sample").textContent = sample;
  configure();
  if (sample === "S0") return show(-1, "", false);
  for (const [index, [name]] of scenarios[sample].entries()) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = name;
    button.onclick = () => {
      if (active !== index || sample === "S4") void openFile(index);
    };
    element("tabs").append(button);
  }
  if (sample === "S2") {
    for (let i = 1; i < scenarios.S2.length; i++) {
      const text = await read(i, false, new AbortController().signal);
      states.set(i, views.preload(text));
    }
  }
  await openFile(0);
}

start().catch(() => {
  status.textContent = "初始化失败 · 请从测量命令重开";
  report("loadFailure", performance.now());
});
