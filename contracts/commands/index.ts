import { object, version } from "../workspace/index.js";
export const descriptions = {
  "workspace.expired": "项目已切换，请重新选择",
  "workspace.untrusted": "请先确认信任此目录",
  "file.invalidPath": "路径无效或超出授权目录",
  "file.denied": "无法访问此文件或链接",
  "file.missing": "原位置已不存在",
  "file.changed": "内容或身份已改变，请先比较",
  "file.limit": "超过安全处理上限",
  "save.incomplete": "写入未完成，原内容或恢复副本已保留",
  "command.unknown": "找不到这项操作",
  "command.stale": "请求已失效，请重新预览",
  "command.denied": "不允许在此范围执行该操作",
  "command.invalid": "请检查输入或配置格式",
  "command.cancelled": "操作已取消",
  "service.unavailable": "服务不可用，请检查本机安装",
  "terminal.paste": "终端未开启安全粘贴或模式已改变，本次未插入",
  "terminal.key": "请手动按回车提交，多行内容请用粘贴",
  "terminal.write": "写入可能只完成一部分，请检查输入框，未自动重试",
  "service.busy": "任务仍在运行",
  "service.timeout": "服务未在限定时间内响应",
  "change.conflict": "版本或路径变化、另有未保存编辑，请重新比较",
  "change.partial": "操作只完成了一部分，请逐项核对",
  "debug.rejected": "适配器拒绝请求。请核对配置、断点和系统调试许可",
  "debug.exited": "调试器已断开，已停止本次会话",
  "git.unsupported": "此仓库的配置、钩子、文件类型或操作状态需要在外部 Git 中处理",
  "git.dirty": "请先处理未保存、未跟踪、暂存或冲突文件，再切换分支",
  "git.markers": "仍有冲突标记，请先合并并保存",
  "language.partialRename": "服务返回的修改缺少符号定义，已中止。请检查索引和构建配置。",
  "change.noPreimage": "没有可安全恢复的原始内容",
  "storage.unsupported": "记录版本不兼容，已保留原件",
} as const;
export type Fault = keyof typeof descriptions;
export function describe(value: unknown): string {
  return typeof value === "string" && Object.hasOwn(descriptions, value)
    ? descriptions[value as Fault]
    : "操作未完成，请重试";
}
export type Effect = "read" | "navigate" | "preview" | "apply" | "undo";
export interface Outcome<T> {
  version: typeof version;
  generation: number;
  effect: Effect;
  value: T;
}
export function receive<T>(
  raw: unknown,
  generation: number,
  effect: Effect,
  valid: (v: unknown) => v is T,
): T {
  if (
    !object(raw) ||
    raw.version !== version ||
    raw.generation !== generation ||
    raw.effect !== effect
  )
    throw "command.stale";
  if (!valid(raw.value)) throw "command.invalid";
  return raw.value;
}
