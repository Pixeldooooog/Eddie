import { opened } from "../../../../contracts/documents/index.js";
import {
  type Adapter,
  adapters,
  type Breakpoint,
  type Config,
  type DebugPreview,
  points,
  type Tool,
} from "../../../../contracts/tools/index.js";
import { object, type Root } from "../../../../contracts/workspace/index.js";
import { node } from "../dom.js";
import { request } from "../ipc.js";
import { ask, control, dialog, field } from "../shell/controls.js";

function stringList(raw: unknown): raw is string[] {
  return Array.isArray(raw) && raw.length <= 128 && raw.every((s) => typeof s === "string");
}
function environment(raw: unknown): raw is Record<string, string> {
  return (
    object(raw) &&
    !Array.isArray(raw) &&
    Object.keys(raw).length <= 64 &&
    Object.entries(raw).every(([k, v]) => /^[a-z_][a-z0-9_]*$/i.test(k) && typeof v === "string")
  );
}
export function parseConfig(raw: unknown): Config {
  if (
    !object(raw) ||
    Object.keys(raw).some(
      (k) =>
        !["adapter", "program", "args", "env", "cwd", "stopOnEntry", "breakpoints"].includes(k),
    ) ||
    typeof raw.adapter !== "string" ||
    !Object.hasOwn(adapters, raw.adapter) ||
    typeof raw.program !== "string" ||
    !raw.program
  )
    throw "command.invalid";
  const { args = [], env = {}, cwd = "", stopOnEntry = false, breakpoints = [] } = raw;
  if (
    !stringList(args) ||
    !environment(env) ||
    !points(breakpoints) ||
    typeof cwd !== "string" ||
    typeof stopOnEntry !== "boolean"
  )
    throw "command.invalid";
  return {
    adapter: raw.adapter as Adapter,
    program: raw.program,
    args,
    env,
    cwd,
    stopOnEntry,
    breakpoints,
  };
}
function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    throw "command.invalid";
  }
}
export function configure(
  root: Root,
  found: Tool[],
  stored: Breakpoint[],
  path?: string,
): Promise<Config> {
  const { box, content } = dialog("启动调试", "debug-config");
  const select = node("select", "");
  for (const { adapter, path: tool } of found) {
    const item = node("option", "", adapters[adapter] + (tool ? "" : " · 未安装"));
    item.disabled = !tool;
    item.value = adapter;
    item.title = tool ?? "";
    select.append(item);
  }
  const candidate = path?.endsWith(".py") ? "python" : path?.endsWith(".go") ? "delve" : "lldb";
  select.value =
    found.find((x) => x.path && x.adapter === candidate)?.adapter ??
    found.find((x) => x.path)?.adapter ??
    "";
  const program = field(
    "目标程序",
    "项目内的可执行文件或 Python 脚本",
    path?.endsWith(".py") ? path : "",
  );
  const cwd = field("工作目录", "留空使用项目根");
  const args = field("启动参数", '["--port", "3000"]', "[]");
  const env = field("环境变量", '{"NAME":"value"}', "{}");
  const stop = node("input", "");
  stop.type = "checkbox";
  const label = (title: string, item: HTMLElement) => {
    const row = node("label", "hstack");
    row.append(node("span", "", title), item);
    content.append(row);
  };
  content.append(
    node(
      "p",
      "hint",
      `${root.name} · LLDB 与 Delve 运行已编译程序。参数填 JSON 字符串数组，环境变量填 JSON 对象。`,
    ),
  );
  label("调试器", select);
  label("目标程序", program);
  label("工作目录", cwd);
  label("启动参数", args);
  label("环境变量", env);
  label("入口暂停", stop);
  let breakpoints = stored;
  let answer: Config | undefined;
  const summary = node("p", "muted", `当前 ${breakpoints.length} 个断点`);
  const actions = node("div", "choices");
  actions.append(
    control("读取 .eddie/debug.json", async () => {
      const result = await request(
        "read",
        {
          location: { ticket: root.ticket, path: ".eddie/debug.json" },
          mode: "readOnly",
          encoding: "utf8",
        },
        opened,
      );
      if (result.kind !== "text" || result.document.text.length > 65536) throw "file.limit";
      const config = parseConfig(parse(result.document.text));
      if (!box.open) return;
      select.value = config.adapter;
      program.value = config.program;
      args.value = JSON.stringify(config.args);
      env.value = JSON.stringify(config.env);
      cwd.value = config.cwd;
      stop.checked = config.stopOnEntry;
      breakpoints = [
        ...stored,
        ...config.breakpoints.filter(
          (b) => !stored.some((p) => p.line === b.line && p.path === b.path),
        ),
      ];
      summary.textContent = `已读入项目配置 · ${breakpoints.length} 个断点。请核对环境变量与表达式。`;
    }),
    control("取消", () => box.close()),
    control(
      "核对启动项",
      () => {
        if (!found.some((t) => t.path && t.adapter === select.value)) throw "service.unavailable";
        answer = parseConfig({
          adapter: select.value,
          program: program.value,
          cwd: cwd.value,
          args: parse(args.value),
          env: parse(env.value),
          breakpoints,
          stopOnEntry: stop.checked,
        });
        box.close();
      },
      undefined,
      false,
      "primary",
    ),
  );
  content.append(summary, actions);
  box.showModal();
  program.focus();
  return new Promise((resolve, reject) => {
    box.onclose = () => (answer ? resolve(answer) : reject("command.cancelled"));
  });
}
export async function approve({ view: v }: DebugPreview) {
  const summary = [
    "会运行本地程序。条件断点或显式求值也可能执行代码。",
    `适配器 ${JSON.stringify([v.tool, ...v.flags])}`,
    `程序 ${JSON.stringify([v.program, ...v.args])}`,
    `目录 ${v.cwd}`,
    `额外环境变量 ${v.environment.join(", ") || "无"}`,
    v.stopOnEntry ? "入口暂停" : "执行至断点",
    ...v.breakpoints.map((p) => `${p.path}:${p.line}${p.condition ? ` · ${p.condition}` : ""}`),
  ];
  return (await ask("确认运行调试程序？", summary.join("\n"), ["启动调试"])) === 0;
}
