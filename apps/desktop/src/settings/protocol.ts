import { object } from "../../../../contracts/workspace/index.js";
export type Scope = "user" | "project" | "local";
export const labels = {
  default: "默认",
  user: "用户",
  project: "项目",
  local: "项目私有",
  environment: "环境变量",
  argument: "启动参数",
};
export type Value = boolean | string | number;
export type Source = { scope: keyof typeof labels; value: Value };
export type Setting = {
  key: string;
  title: string;
  aliases: string;
  restart: boolean;
  layers: Source[];
  effective: Source;
  scopes: Scope[];
} & (
  | { kind: "toggle" }
  | { kind: "choice"; choices: string[] }
  | { kind: "number"; min: number; max: number }
);
export type CatalogEntry = {
  id: string;
  title: string;
  group: string;
  key: string;
  keywords: string;
};
export type Page = { version: 1; items: Setting[]; commands: CatalogEntry[]; project: boolean };
export interface Preview {
  version: 1;
  token: string;
  scope: Scope;
  key: string;
  file: string;
  previous: Value | null;
  next: Value | null;
  before: Source;
  after: Source;
  seconds: number;
}
export interface Receipt {
  version: 1;
  undo: string | null;
  result: Setting;
}
const string = (v: unknown): v is string => typeof v === "string";
const scope = (v: unknown): v is Scope => v === "user" || v === "local" || v === "project";
const value = (v: unknown): v is Value =>
  string(v) || typeof v === "boolean" || typeof v === "number";
const source = (v: unknown): v is Source =>
  object(v) && string(v.scope) && Object.hasOwn(labels, v.scope) && value(v.value);
export function setting(v: unknown): v is Setting {
  return (
    object(v) &&
    string(v.key) &&
    string(v.title) &&
    string(v.aliases) &&
    typeof v.restart === "boolean" &&
    Array.isArray(v.layers) &&
    v.layers.every(source) &&
    source(v.effective) &&
    Array.isArray(v.scopes) &&
    v.scopes.every(scope) &&
    (v.kind === "toggle" ||
      (v.kind === "number" && Number.isInteger(v.min) && Number.isInteger(v.max)) ||
      (v.kind === "choice" && Array.isArray(v.choices) && v.choices.every(string)))
  );
}
export function commands(v: unknown): v is CatalogEntry[] {
  return (
    Array.isArray(v) &&
    v.every(
      (item) =>
        object(item) && [item.id, item.title, item.group, item.key, item.keywords].every(string),
    )
  );
}
export function page(v: unknown): v is Page {
  return (
    object(v) &&
    v.version === 1 &&
    Array.isArray(v.items) &&
    v.items.every(setting) &&
    commands(v.commands) &&
    typeof v.project === "boolean"
  );
}
export function preview(v: unknown): v is Preview {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.key) &&
    string(v.token) &&
    string(v.file) &&
    scope(v.scope) &&
    (v.previous === null || value(v.previous)) &&
    (v.next === null || value(v.next)) &&
    source(v.before) &&
    source(v.after) &&
    typeof v.seconds === "number"
  );
}
export function receipt(v: unknown): v is Receipt {
  return object(v) && v.version === 1 && (v.undo === null || string(v.undo)) && setting(v.result);
}
export function format(v: Value | null) {
  if (v === null) return "继承";
  if (typeof v === "boolean") return v ? "开启" : "关闭";
  const names: Record<string, string> = {
    system: "跟随系统",
    dark: "深色",
    light: "浅色",
    bottom: "底部",
    right: "右侧",
  };
  return names[String(v)] ?? String(v);
}
