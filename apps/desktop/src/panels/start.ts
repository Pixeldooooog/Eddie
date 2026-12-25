import { type Capabilities, type Provider, providers } from "../../../../contracts/panels/index.js";
import { node } from "../dom.js";
import { ask, control } from "../shell/controls.js";
import type { Project } from "../workspace.js";

export type Agent = Exclude<Provider, "shell">;
export type Start = (agent: Agent, resume: boolean, choose?: boolean) => unknown;
export function launcher(
  project: Project,
  items: Capabilities[],
  start: Start,
  refresh: () => unknown,
) {
  const pane = node("div", "agent-launch");
  const head = node("div", "hstack");
  const root = project.root;
  head.append(
    node("h2", "truncate", root?.name ?? "编程助手"),
    control("重新检查本机安装", refresh, "refresh", true, "push"),
  );
  pane.append(head);
  if (!root || root.singleFile) {
    pane.append(
      node(
        "p",
        "muted",
        root
          ? "单文件只授予文件访问。打开项目文件夹后可启动助手。"
          : "打开项目文件夹，再选择本机的编程助手。",
      ),
      control("打开文件夹", () => project.change("choose", { append: false }), "folder"),
    );
    return pane;
  }
  pane.append(node("p", "muted", "在这里运行本机 CLI。登录、权限和会话由各自的程序管理。"));
  for (const item of items) {
    const agent = item.provider;
    if (agent === "shell") continue;
    const row = node("div", "agent-choice");
    const mark = node(
      "span",
      `agent-icon ${agent}`,
      agent === "claude" ? "Cl" : agent === "codex" ? "Co" : ">_",
    );
    const title = node("div", "vstack");
    title.append(
      node("strong", "", providers[agent]),
      node(
        "span",
        "muted",
        agent === "custom" ? "选择可执行文件" : item.available ? "本机可用" : "未找到程序",
      ),
    );
    const open = control(
      agent === "custom" || !item.available ? "选择…" : "新建",
      () => start(agent, false, !item.available),
      agent === "custom" ? "folder" : "play",
      false,
      "push",
    );
    row.append(mark, title, open);
    if (item.resume && item.available) row.append(control("继续", () => start(agent, true)));
    row.title = item.mode;
    pane.append(row);
  }
  if (items.some((c) => !c.available && c.provider !== "custom"))
    pane.append(
      node("p", "muted", "未找到时请安装官方 CLI 并完成登录，或直接选择已安装的可执行文件。"),
    );
  const hints = node("dl", "agent-hints");
  for (const [key, label] of [
    ["⌘L", "添加目录或选区引用"],
    ["⌥⌘L", "插入选中正文"],
    ["⇧⌘L", "返回助手输入框"],
  ] as const) {
    hints.append(node("dt", "", label), node("dd", "", key));
  }
  pane.append(hints, node("p", "muted", "仅手动插入。核对输入框后由你按回车。"));
  return pane;
}
export async function confirmLaunch(
  agent: Agent,
  root: string,
  resume: boolean,
  mode: string,
  choose: boolean,
) {
  const target = agent === "custom" ? "自选程序" : providers[agent];
  const details = [
    `工作目录  ${root}`,
    mode,
    choose ? "仅选择自己安装并信任的本机程序。" : "",
    resume ? "由官方 CLI 继续此目录最近的会话。Eddie 不读取历史。" : "",
    agent === "custom"
      ? "程序可使用当前用户权限。没有额外沙箱。"
      : "CLI 可能读取项目配置或调用工具。权限以实际 CLI 为准。",
  ]
    .filter(Boolean)
    .join("\n");
  return (
    (await ask(`${resume ? "继续" : "启动"} ${target}`, details, [
      choose ? "选择程序并启动" : resume ? "继续会话" : "启动",
    ])) === 0
  );
}
