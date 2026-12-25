import type { Format, Position, Revision } from "../documents/index.js";
import { number, string } from "../files/index.js";
import { object } from "../workspace/index.js";
import manifest from "./packs.json" with { type: "json" };
export type Pack = Omit<(typeof manifest.packs)[number], "filenames" | "extensions" | "args"> & {
  filenames: string[];
  extensions: string[];
  args: string[];
};
export const packs: readonly Pack[] = manifest.packs;
export const capabilities = {
  definition: "跳到定义",
  typeDefinition: "跳到类型定义",
  implementation: "查找实现",
  references: "查找引用",
  hover: "悬浮说明",
  completion: "补全",
  diagnostics: "诊断",
  callHierarchy: "调用层级",
  documentSymbol: "文档符号",
  formatting: "格式化",
  rename: "重命名",
  codeAction: "代码动作",
} as const;
export type Capability = keyof typeof capabilities;
export interface Tool {
  name: string;
  installed: boolean;
}
export interface Discovery {
  version: 1;
  language: string;
  server: Tool | null;
  sdk: Tool | null;
  formatter: Tool | null;
  debugger: Tool | null;
}
export type Encoding = "utf-8" | "utf-16" | "utf-32";
export type Lease = {
  version: 1;
  id: string;
  root: string;
  server: string;
  generation: number;
  encoding: Encoding;
  capabilities: Capability[];
  state: "starting" | "ready" | "idle" | "stopped" | "failed";
};
export type Document = {
  path: string;
  language: string;
  documentVersion: number;
  text: string;
  format: Format;
  disk: Revision;
  dirty: boolean;
};
export type Anchor = { path: string; start: Position; end: Position; label: string };
export type Diagnostic = {
  documentVersion: number;
  target: Anchor;
  severity: number;
  message: string;
};
function tool(v: unknown): v is Tool | null {
  return v === null || (object(v) && string(v.name) && typeof v.installed === "boolean");
}
export function discovery(v: unknown): v is Discovery {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.language) &&
    tool(v.server) &&
    tool(v.sdk) &&
    tool(v.formatter) &&
    tool(v.debugger)
  );
}
export function lease(v: unknown): v is Lease {
  return (
    object(v) &&
    Object.keys(v).length === 8 &&
    v.version === 1 &&
    string(v.id) &&
    string(v.root) &&
    string(v.server) &&
    number(v.generation) &&
    v.generation > 0 &&
    string(v.encoding) &&
    ["utf-8", "utf-16", "utf-32"].includes(v.encoding) &&
    string(v.state) &&
    ["ready", "idle", "starting", "stopped", "failed"].includes(v.state) &&
    Array.isArray(v.capabilities) &&
    v.capabilities.every((c) => string(c) && Object.hasOwn(capabilities, c))
  );
}
export function position(v: unknown): v is Position {
  return object(v) && number(v.line) && number(v.utf16);
}
export function anchor(v: unknown): v is Anchor {
  return (
    object(v) &&
    string(v.path) &&
    string(v.label) &&
    position(v.start) &&
    position(v.end) &&
    (v.start.line < v.end.line || (v.start.line === v.end.line && v.start.utf16 <= v.end.utf16))
  );
}
export function diagnostic(v: unknown): v is Diagnostic {
  return (
    object(v) &&
    anchor(v.target) &&
    number(v.documentVersion) &&
    number(v.severity) &&
    v.severity >= 1 &&
    v.severity <= 4 &&
    string(v.message)
  );
}
