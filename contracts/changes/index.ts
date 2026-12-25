import { type Format, type Revision, revision } from "../documents/index.js";
import { number, string } from "../files/index.js";
import { object } from "../workspace/index.js";
export const origins = {
  earlier: "会话前已有",
  during: "会话期间出现",
  unknown: "来源未知",
  eddie: "Eddie 批量编辑",
};
export const kinds = {
  modified: "修改",
  added: "新增",
  deleted: "删除",
  renamed: "改名",
  binary: "二进制",
  missing: "缺失",
  conflict: "冲突",
};
export const phases = {
  pending: "未执行",
  writing: "写入中断，待核对",
  applied: "已写入",
  conflict: "发生冲突",
  failed: "写入失败",
  uncertain: "结果待核对",
  reverted: "已撤销",
};
export type Item = {
  path: string;
  old: string | null;
  origin: keyof typeof origins;
  prior: boolean;
  kind: keyof typeof kinds;
  reason: string | null;
};
export type Overview = {
  version: 1;
  id: string;
  git: boolean;
  reset: boolean;
  skipped: number;
  items: Item[];
};
export type Hunk = { old: number; new: number; removed: string; added: string };
export type Comparison = {
  path: string;
  parent: string;
  disk: Revision | null;
  hunks: Hunk[];
  reversible: boolean;
  reason: string | null;
};
export type Intent = { path: string; disk: Revision; text: string; format: Format };
export type Binding = { path: string; lease: string; version: number };
export type Preview = { version: 1; id: string; items: Comparison[] };
export type Outcome = { path: string; phase: keyof typeof phases; saved: Revision | null };
export type Receipt = { version: 1; id: string; at: number; complete: boolean; entries: Outcome[] };
const nullable = (v: unknown) => v === null || string(v);
export function overview(v: unknown): v is Overview {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.id) &&
    typeof v.git === "boolean" &&
    typeof v.reset === "boolean" &&
    number(v.skipped) &&
    Array.isArray(v.items) &&
    v.items.length <= 200000 &&
    v.items.every(
      (x) =>
        object(x) &&
        string(x.path) &&
        nullable(x.old) &&
        typeof x.prior === "boolean" &&
        string(x.origin) &&
        Object.hasOwn(origins, x.origin) &&
        string(x.kind) &&
        Object.hasOwn(kinds, x.kind) &&
        nullable(x.reason),
    )
  );
}
export function hunks(v: unknown): v is Hunk[] {
  return (
    Array.isArray(v) &&
    v.length <= 4096 &&
    v.every(
      (h) => object(h) && number(h.old) && number(h.new) && string(h.removed) && string(h.added),
    )
  );
}
export function comparison(v: unknown): v is Comparison {
  return (
    object(v) &&
    string(v.path) &&
    string(v.parent) &&
    (v.disk === null || revision(v.disk)) &&
    nullable(v.reason) &&
    typeof v.reversible === "boolean" &&
    hunks(v.hunks)
  );
}
export function preview(v: unknown): v is Preview {
  return (
    object(v) &&
    v.version === 1 &&
    string(v.id) &&
    Array.isArray(v.items) &&
    v.items.length > 0 &&
    v.items.length <= 200 &&
    v.items.every(comparison)
  );
}
export function receipt(v: unknown): v is Receipt {
  return (
    object(v) &&
    Object.keys(v).length === 5 &&
    v.version === 1 &&
    string(v.id) &&
    number(v.at) &&
    typeof v.complete === "boolean" &&
    Array.isArray(v.entries) &&
    v.entries.length > 0 &&
    v.entries.length <= 200 &&
    v.entries.every(
      (e) =>
        object(e) &&
        Object.keys(e).length === 3 &&
        string(e.path) &&
        string(e.phase) &&
        Object.hasOwn(phases, e.phase) &&
        (e.saved === null
          ? !["applied", "reverted"].includes(e.phase)
          : revision(e.saved) && Object.keys(e.saved).length === 4),
    ) &&
    v.complete === v.entries.every((e: Outcome) => ["applied", "reverted"].includes(e.phase))
  );
}
